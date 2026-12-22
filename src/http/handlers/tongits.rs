use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::events::MatchUpdated;
use crate::games::cards::{Card, Rank, Suit};
use crate::games::tongits::{
    TongitsError, TongitsPhase, TongitsState, apply_discard, apply_draw_stock, apply_expose_meld, apply_pickup_discard,
    apply_sapaw,
};
use crate::http::handlers::pusoy_dos::CardInput;
use crate::http::handlers::rooms;
use crate::models::{GameKind, GameMatch, MatchStatus, Player, Room, Seat, SeatStatus};

#[laravel::input]
#[validate(authenticated)]
pub struct PickupDiscardInput {
    #[validate(min_items(2), max_items(12))]
    #[serde(rename = "handCards", alias = "hand_cards")]
    pub hand_cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExposeMeldInput {
    #[validate(min_items(3), max_items(13))]
    pub cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SapawInput {
    #[validate(required, max_length(32))]
    #[serde(rename = "meldId", alias = "meld_id")]
    pub meld_id: String,
    #[validate(min_items(1), max_items(12))]
    pub cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DiscardInput {
    pub card: CardInput,
}

pub async fn draw_stock(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let (room, game_match, acting_seat) = load_turn_context(&raw_code, match_id, &player).await?;
    let state = parse_state(&game_match)?;

    let next_state = match apply_draw_stock(state, acting_seat.id) {
        Ok(s) => s,
        Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
        Err(err) => invalid!("stock" => err.to_string()),
    };

    commit_state(room.code.clone(), game_match, next_state, "draw_stock").await?;
    Ok(redirect!(rooms::show, room.code))
}

pub async fn pickup_discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<PickupDiscardInput>,
) -> laravel::Result<Redirect> {
    let (room, game_match, acting_seat) = load_turn_context(&raw_code, match_id, &player).await?;
    let hand_cards = parse_cards(&form.hand_cards)?;
    let state = parse_state(&game_match)?;

    let next_state = match apply_pickup_discard(state, acting_seat.id, &hand_cards) {
        Ok(s) => s,
        Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
        Err(err) => invalid!("meld" => err.to_string()),
    };

    commit_state(room.code.clone(), game_match, next_state, "pickup_discard").await?;
    Ok(redirect!(rooms::show, room.code))
}

pub async fn meld(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<ExposeMeldInput>,
) -> laravel::Result<Redirect> {
    let (room, game_match, acting_seat) = load_turn_context(&raw_code, match_id, &player).await?;
    let cards = parse_cards(&form.cards)?;
    let state = parse_state(&game_match)?;

    let next_state = match apply_expose_meld(state, acting_seat.id, &cards) {
        Ok(s) => s,
        Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
        Err(err) => invalid!("meld" => err.to_string()),
    };

    commit_state(room.code.clone(), game_match, next_state, "expose_meld").await?;
    Ok(redirect!(rooms::show, room.code))
}

pub async fn sapaw(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<SapawInput>,
) -> laravel::Result<Redirect> {
    let (room, game_match, acting_seat) = load_turn_context(&raw_code, match_id, &player).await?;
    let cards = parse_cards(&form.cards)?;
    let state = parse_state(&game_match)?;

    let next_state = match apply_sapaw(state, acting_seat.id, &form.meld_id, &cards) {
        Ok(s) => s,
        Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
        Err(err) => invalid!("sapaw" => err.to_string()),
    };

    commit_state(room.code.clone(), game_match, next_state, "sapaw").await?;
    Ok(redirect!(rooms::show, room.code))
}

pub async fn discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<DiscardInput>,
) -> laravel::Result<Redirect> {
    let (room, game_match, acting_seat) = load_turn_context(&raw_code, match_id, &player).await?;
    let card = parse_card(&form.card)?;
    let state = parse_state(&game_match)?;

    let next_state = match apply_discard(state, acting_seat.id, card) {
        Ok(s) => s,
        Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
        Err(err) => invalid!("card" => err.to_string()),
    };

    commit_state(room.code.clone(), game_match, next_state, "discard").await?;
    Ok(redirect!(rooms::show, room.code))
}

pub fn parse_state(game_match: &GameMatch) -> laravel::Result<TongitsState> {
    serde_json::from_value(game_match.state.clone())
        .map_err(|err| laravel::Error::msg(format!("Corrupt Tongits state: {err}")))
}

fn parse_card(input: &CardInput) -> laravel::Result<Card> {
    let rank = Rank::parse_code(&input.rank).ok_or_else(|| laravel::Error::msg("Invalid rank."))?;
    let suit = Suit::parse_code(&input.suit).ok_or_else(|| laravel::Error::msg("Invalid suit."))?;
    Ok(Card::new(rank, suit))
}

fn parse_cards(inputs: &[CardInput]) -> laravel::Result<Vec<Card>> {
    inputs.iter().map(parse_card).collect()
}

async fn commit_state(
    room_code: String,
    mut game_match: GameMatch,
    next_state: TongitsState,
    action_reason: &str,
) -> laravel::Result<()> {
    let state_json = serde_json::to_value(&next_state)
        .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;
    let completed = next_state.public.phase == TongitsPhase::Completed;
    let winner_player_id = next_state.public.winner_player_id;
    let next_seat_id = next_state.public.current_seat_id;
    let standings = next_state.public.standings;

    db::transaction(async |_| {
        if completed {
            let now = laravel::now().timestamp();
            for entry in &standings {
                let mut seat = Seat::find_or_fail(entry.seat_id).await?;
                update!(seat {
                    placement: Some(entry.placement),
                    outcome: Some(&entry.outcome),
                })
                .await?;
            }

            update!(game_match {
                status: MatchStatus::Completed,
                state: state_json.clone(),
                current_seat_id: None::<u64>,
                winner_player_id,
                ended_at: Some(now),
            })
            .await?;

            MatchUpdated {
                code: room_code,
                match_id: game_match.id,
                status: "completed".into(),
                reason: "completed".into(),
            }
            .dispatch()
            .await?;
        } else {
            update!(game_match {
                state: state_json.clone(),
                current_seat_id: next_seat_id,
            })
            .await?;

            MatchUpdated {
                code: room_code,
                match_id: game_match.id,
                status: "active".into(),
                reason: action_reason.into(),
            }
            .dispatch()
            .await?;
        }

        Ok::<_, laravel::Error>(())
    })
    .await
}

async fn load_turn_context(
    raw_code: &str,
    match_id: u64,
    player: &Authenticated<Player>,
) -> laravel::Result<(Room, GameMatch, Seat)> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    let Some(game_match) = GameMatch::query()
        .filter(
            GameMatch::id.eq(match_id)
                & GameMatch::room_id.eq(room.id)
                & GameMatch::game.eq(GameKind::Tongits)
                & GameMatch::status.eq(MatchStatus::Active),
        )
        .first()
        .await?
    else {
        laravel::abort!(404, "Active Tongits match not found in this room.");
    };

    if !room.is_member(player.id).await? {
        laravel::abort!(403, "You are not a member of this room.");
    }

    let seats = game_match.seats_in_order().await?;
    let Some(acting_seat) = seats.iter().find(|s| s.player_id == player.id).cloned() else {
        laravel::abort!(403, "Spectators cannot play in an active match.");
    };
    if acting_seat.status != SeatStatus::Active {
        laravel::abort!(403, "Your seat is no longer active.");
    }
    if game_match.current_seat_id != Some(acting_seat.id) {
        laravel::abort!(403, "It is not your turn.");
    }

    Ok((room, game_match, acting_seat))
}
