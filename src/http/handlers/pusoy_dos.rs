use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::events::MatchUpdated;
use crate::games::cards::{Card, Rank, Suit};
use crate::games::pusoy_dos::{PlayError, PusoyDosState, SeatSnapshot, apply_pass, apply_play};
use crate::http::handlers::rooms;
use crate::models::{GameKind, GameMatch, MatchStatus, Player, PusoyDosHand, Room, Seat, SeatStatus};

#[laravel::input]
pub struct CardInput {
    #[validate(required, one_of(["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"]))]
    pub rank: String,
    #[validate(required, one_of(["C", "S", "H", "D"]))]
    pub suit: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PlayCardsInput {
    #[validate(min_items(1), max_items(5))]
    pub cards: Vec<CardInput>,
}

pub async fn play(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<PlayCardsInput>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;

    let mut played_cards = Vec::with_capacity(form.cards.len());
    for card_input in &form.cards {
        let rank = Rank::parse_code(&card_input.rank).ok_or_else(|| laravel::Error::msg("Invalid rank."))?;
        let suit = Suit::parse_code(&card_input.suit).ok_or_else(|| laravel::Error::msg("Invalid suit."))?;
        played_cards.push(Card::new(rank, suit));
    }

    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (mut game_match, seats, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;

        let state: PusoyDosState = serde_json::from_value(game_match.state.clone())
            .map_err(|err| laravel::Error::msg(format!("Corrupt Pusoy Dos state: {err}")))?;
        let snapshots: Vec<SeatSnapshot> = seats
            .iter()
            .map(|s| SeatSnapshot {
                id: s.id,
                player_id: s.player_id,
                status: s.status,
            })
            .collect();

        let outcome = match apply_play(state, &snapshots, acting_seat.id, &played_cards) {
            Ok(outcome) => outcome,
            Err(PlayError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("cards" => err.to_string()),
        };

        let new_state_json = serde_json::to_value(&outcome.state)
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
        let five_card_record = outcome.combo.five_card_category().zip(outcome.combo.rank_score());
        let five_card_json = serde_json::to_value(outcome.combo.sorted_cards())
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize cards: {err}")))?;
        let next_seat_id = outcome.state.public.current_seat_id;

        if let Some((category, rank_score)) = five_card_record {
            create!(PusoyDosHand {
                match_id: game_match.id,
                player_id,
                category: category.as_str(),
                rank_score,
                cards: five_card_json,
            })
            .await?;
        }

        if outcome.completed {
            let now = laravel::now().timestamp();
            for entry in &outcome.standings {
                let mut seat = Seat::find_or_fail(entry.seat_id).await?;
                update!(seat {
                    placement: Some(entry.placement),
                    outcome: Some(&entry.outcome),
                })
                .await?;
            }

            update!(game_match {
                status: MatchStatus::Completed,
                state: new_state_json,
                current_seat_id: None::<u64>,
                winner_player_id: outcome.winner_player_id,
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
            if let Some(exited) = outcome
                .state
                .public
                .standings
                .iter()
                .find(|s| s.seat_id == acting_seat.id)
            {
                let mut seat = Seat::find_or_fail(exited.seat_id).await?;
                update!(seat {
                    placement: Some(exited.placement),
                    outcome: Some(&exited.outcome),
                })
                .await?;
            }

            update!(game_match {
                state: new_state_json,
                current_seat_id: next_seat_id,
            })
            .await?;

            MatchUpdated {
                code: room_code,
                match_id: game_match.id,
                status: "active".into(),
                reason: "played".into(),
            }
            .dispatch()
            .await?;
        }

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn pass(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room = load_open_member_room(&raw_code, player.id).await?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let player_id = player.id;

    db::transaction(async |_| {
        let (mut game_match, seats, acting_seat) = load_locked_turn_context(room_id, match_id, player_id).await?;

        let state: PusoyDosState = serde_json::from_value(game_match.state.clone())
            .map_err(|err| laravel::Error::msg(format!("Corrupt Pusoy Dos state: {err}")))?;
        let snapshots: Vec<SeatSnapshot> = seats
            .iter()
            .map(|s| SeatSnapshot {
                id: s.id,
                player_id: s.player_id,
                status: s.status,
            })
            .collect();

        let (next_state, trick_cleared) = match apply_pass(state, &snapshots, acting_seat.id) {
            Ok(res) => res,
            Err(PlayError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("pass" => err.to_string()),
        };

        let new_state_json = serde_json::to_value(&next_state)
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
        let next_seat_id = next_state.public.current_seat_id;

        update!(game_match {
            state: new_state_json,
            current_seat_id: next_seat_id,
        })
        .await?;

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: "active".into(),
            reason: if trick_cleared { "trick_cleared" } else { "passed" }.into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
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

async fn load_locked_turn_context(
    room_id: u64,
    match_id: u64,
    player_id: u64,
) -> laravel::Result<(GameMatch, Vec<Seat>, Seat)> {
    let Some(game_match) = GameMatch::query()
        .filter(
            GameMatch::id.eq(match_id)
                & GameMatch::room_id.eq(room_id)
                & GameMatch::game.eq(GameKind::PusoyDos)
                & GameMatch::status.eq(MatchStatus::Active),
        )
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "Active Pusoy Dos match not found in this room.");
    };

    let seats = game_match.seats_in_order().await?;
    let Some(acting_seat) = seats.iter().find(|s| s.player_id == player_id).cloned() else {
        laravel::abort!(403, "Spectators cannot play in an active match.");
    };
    if acting_seat.status != SeatStatus::Active {
        laravel::abort!(403, "Your seat is no longer active.");
    }
    if game_match.current_seat_id != Some(acting_seat.id) {
        laravel::abort!(403, "It is not your turn.");
    }

    Ok((game_match, seats, acting_seat))
}
