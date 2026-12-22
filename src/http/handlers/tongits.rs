use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::events::MatchUpdated;
use crate::games::cards::{Card, DeckShuffler, Rank, Suit, standard_deck};
use crate::games::tongits::{
    FightResponse, MeldKind, TongitsError, TongitsPhase, TongitsState, apply_call_fight, apply_discard,
    apply_draw_stock, apply_expose_meld, apply_fight_response, apply_pickup_discard, apply_sapaw, deal_next_hand,
    evaluate_secret_melds,
};
use crate::http::handlers::pusoy_dos::CardInput;
use crate::http::handlers::rooms;
use crate::models::{GameKind, GameMatch, MatchStatus, Player, Room, Seat, SeatStatus, TongitsHandResult, TongitsMeld};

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

#[laravel::input]
#[validate(authenticated)]
pub struct FightResponseInput {
    #[validate(required, one_of(["challenge", "fold"]))]
    pub decision: String,
}

pub async fn draw_stock(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_draw_stock(state, acting_seat.id) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("stock" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "draw_stock").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn pickup_discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<PickupDiscardInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let hand_cards = parse_cards(&form.hand_cards)?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_pickup_discard(state, acting_seat.id, &hand_cards) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("meld" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "pickup_discard").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn meld(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<ExposeMeldInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let cards = parse_cards(&form.cards)?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_expose_meld(state, acting_seat.id, &cards) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("meld" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "expose_meld").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn sapaw(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<SapawInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let cards = parse_cards(&form.cards)?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_sapaw(state, acting_seat.id, &form.meld_id, &cards) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("sapaw" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "sapaw").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<DiscardInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let card = parse_card(&form.card)?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_discard(state, acting_seat.id, card) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("card" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "discard").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn fight(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;
        let state = parse_state(&game_match)?;
        let next_state = match apply_call_fight(state, acting_seat.id) {
            Ok(s) => s,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("fight" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "fight").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn fight_response(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<FightResponseInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let decision = match form.decision.as_str() {
        "challenge" => FightResponse::Challenge,
        "fold" => FightResponse::Fold,
        _ => invalid!("decision" => "Invalid Fight response."),
    };
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, seats) = load_locked_active_tongits_match(room_id, match_id).await?;
        let Some(acting_seat) = seats.iter().find(|s| s.player_id == player_id).cloned() else {
            laravel::abort!(403, "Spectators cannot respond to a Fight.");
        };
        if acting_seat.status != SeatStatus::Active {
            laravel::abort!(403, "Your seat is no longer active.");
        }

        let state = parse_state(&game_match)?;
        let next_state = match apply_fight_response(state, acting_seat.id, decision) {
            Ok(s) => s,
            Err(TongitsError::NotFightResponder) => laravel::abort!(403, "You are not a responder in this Fight."),
            Err(err) => invalid!("fight" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "fight_response").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn next_hand(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    shuffler: Inject<dyn DeckShuffler>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let mut deck = standard_deck();
    shuffler.shuffle(&mut deck);
    let room_code = room.code.clone();
    let room_id = room.id;
    let host_id = room.host_id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (game_match, seats) = load_locked_active_tongits_match(room_id, match_id).await?;
        let is_seated = seats.iter().any(|s| s.player_id == player_id);
        if !is_seated && host_id != player_id {
            laravel::abort!(403, "Only a seated Player or the Host can start the next hand.");
        }

        let state = parse_state(&game_match)?;
        let next_state = match deal_next_hand(state, deck) {
            Ok(s) => s,
            Err(err) => invalid!("hand" => err.to_string()),
        };
        commit_state_in_tx(room_code, game_match, next_state, "next_hand").await
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub fn parse_state(game_match: &GameMatch) -> laravel::Result<TongitsState> {
    serde_json::from_value(game_match.state.clone())
        .map_err(|err| laravel::Error::msg(format!("Corrupt Tongits state: {err}")))
}

/// Persists structured Tongits hand results and exposed Melds for Stats (#12).
/// Must be called inside the transaction that transitions a hand to `HandOver` or `Completed`.
pub async fn persist_hand_records(match_id: u64, state: &TongitsState) -> laravel::Result<()> {
    if !matches!(state.public.phase, TongitsPhase::HandOver | TongitsPhase::Completed) {
        return Ok(());
    }
    let hand_number = state.public.hand_number as i32;
    let turn_count = state.public.turn_count as i32;
    let winner_seat_id = state.public.winner_seat_id;
    let win_method = state.public.win_method.clone();

    for seat in &state.public.seats {
        let is_winner = winner_seat_id == Some(seat.seat_id);
        let cards = state
            .private
            .hands
            .get(&seat.seat_id.to_string())
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let deadwood = evaluate_secret_melds(cards).deadwood as i32;
        let row_method = if is_winner { win_method.clone() } else { None };

        create!(TongitsHandResult {
            match_id,
            player_id: seat.player_id,
            hand_number,
            is_winner,
            win_method: row_method,
            is_burned: seat.is_burned,
            deadwood,
            turn_count,
        })
        .await?;
    }

    for meld in &state.public.exposed_melds {
        let Some(owner) = state.public.seats.iter().find(|s| s.seat_id == meld.owner_seat_id) else {
            continue;
        };
        let kind = match meld.kind {
            MeldKind::Set => "set",
            MeldKind::Run => "run",
        };
        let owner_cards = meld.owner_cards();
        let cards_json = serde_json::to_value(owner_cards)
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits meld cards: {err}")))?;

        create!(TongitsMeld {
            match_id,
            player_id: owner.player_id,
            hand_number,
            kind,
            size: owner_cards.len() as i32,
            cards: cards_json,
        })
        .await?;
    }

    Ok(())
}

fn parse_card(input: &CardInput) -> laravel::Result<Card> {
    let rank = Rank::parse_code(&input.rank).ok_or_else(|| laravel::Error::msg("Invalid rank."))?;
    let suit = Suit::parse_code(&input.suit).ok_or_else(|| laravel::Error::msg("Invalid suit."))?;
    Ok(Card::new(rank, suit))
}

fn parse_cards(inputs: &[CardInput]) -> laravel::Result<Vec<Card>> {
    inputs.iter().map(parse_card).collect()
}

async fn commit_state_in_tx(
    room_code: String,
    mut game_match: GameMatch,
    next_state: TongitsState,
    action_reason: &str,
) -> laravel::Result<()> {
    let state_json = serde_json::to_value(&next_state)
        .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;
    let hand_finished = matches!(
        next_state.public.phase,
        TongitsPhase::HandOver | TongitsPhase::Completed
    );
    let completed = next_state.public.phase == TongitsPhase::Completed;
    let winner_player_id = next_state.public.winner_player_id;
    let next_seat_id = next_state.public.current_seat_id;
    let standings = next_state.public.standings.clone();

    if hand_finished {
        persist_hand_records(game_match.id, &next_state).await?;
    }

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
            state: state_json,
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
            state: state_json,
            current_seat_id: next_seat_id,
        })
        .await?;

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: "active".into(),
            reason: if next_state.public.phase == TongitsPhase::HandOver {
                "hand_over".into()
            } else {
                action_reason.into()
            },
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

async fn load_open_member_room(raw_code: &str, player_id: u64) -> laravel::Result<Room> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };
    if !room.is_member(player_id).await? {
        laravel::abort!(403, "You are not a member of this room.");
    }
    Ok(room)
}

async fn load_locked_active_tongits_match(room_id: u64, match_id: u64) -> laravel::Result<(GameMatch, Vec<Seat>)> {
    let Some(game_match) = GameMatch::query()
        .filter(
            GameMatch::id.eq(match_id)
                & GameMatch::room_id.eq(room_id)
                & GameMatch::game.eq(GameKind::Tongits)
                & GameMatch::status.eq(MatchStatus::Active),
        )
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "Active Tongits match not found in this room.");
    };

    let seats = game_match.seats_in_order().await?;
    Ok((game_match, seats))
}

async fn load_locked_turn_context(room_id: u64, match_id: u64, player_id: u64) -> laravel::Result<(GameMatch, Seat)> {
    let (game_match, seats) = load_locked_active_tongits_match(room_id, match_id).await?;

    let Some(acting_seat) = seats.iter().find(|s| s.player_id == player_id).cloned() else {
        laravel::abort!(403, "Spectators cannot play in an active match.");
    };
    if acting_seat.status != SeatStatus::Active {
        laravel::abort!(403, "Your seat is no longer active.");
    }
    if game_match.current_seat_id != Some(acting_seat.id) {
        laravel::abort!(403, "It is not your turn.");
    }

    Ok((game_match, acting_seat))
}
