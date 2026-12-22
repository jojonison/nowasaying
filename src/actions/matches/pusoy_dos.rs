use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use super::{SeatFinalization, complete_match_in_tx, lock_active_turn_seat};
use crate::actions::rooms;
use crate::events::MatchUpdated;
use crate::games::cards::Card;
use crate::games::pusoy_dos::{
    PlayError, PusoyDosState, SeatSnapshot, StandingEntry, apply_forfeit, apply_pass, apply_play, apply_skip,
};
use crate::models::{GameKind, GameMatch, PusoyDosHand, Seat};

pub(super) fn parse_state(game_match: &GameMatch) -> laravel::Result<PusoyDosState> {
    serde_json::from_value(game_match.state.clone())
        .map_err(|err| laravel::Error::msg(format!("Corrupt Pusoy Dos state: {err}")))
}

pub(super) fn ensure_seat_not_finished(game_match: &GameMatch, seat_id: u64) -> laravel::Result<()> {
    let state = parse_state(game_match)?;
    if state.public.finished_seat_ids.contains(&seat_id) {
        laravel::abort!(422, "That seat has already finished the match.");
    }
    Ok(())
}

pub(super) async fn play(raw_code: &str, match_id: u64, player_id: u64, cards: &[Card]) -> laravel::Result<String> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();

    let event = db::transaction(async |_| {
        let (game_match, seats, acting_seat) =
            lock_active_turn_seat(room.id, match_id, GameKind::PusoyDos, player_id).await?;

        let state = parse_state(&game_match)?;
        let snapshots = seat_snapshots(&seats);

        let outcome = match apply_play(state, &snapshots, acting_seat.id, cards) {
            Ok(outcome) => outcome,
            Err(PlayError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("cards" => err.to_string()),
        };

        if let Some((category, rank_score)) = outcome.combo.five_card_category().zip(outcome.combo.rank_score()) {
            let cards_json = serde_json::to_value(outcome.combo.sorted_cards())
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize cards: {err}")))?;
            create!(PusoyDosHand {
                match_id: game_match.id,
                player_id,
                category: category.as_str(),
                rank_score,
                cards: cards_json,
            })
            .await?;
        }

        let exited = if !outcome.completed {
            outcome
                .state
                .public
                .standings
                .iter()
                .find(|s| s.seat_id == acting_seat.id)
                .cloned()
        } else {
            None
        };

        commit_outcome_in_tx(
            &room_code,
            game_match,
            outcome.state,
            outcome.completed,
            outcome.winner_player_id,
            &outcome.standings,
            exited.as_ref(),
            "played",
        )
        .await
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub(super) async fn pass(raw_code: &str, match_id: u64, player_id: u64) -> laravel::Result<String> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();

    let event = db::transaction(async |_| {
        let (mut game_match, seats, acting_seat) =
            lock_active_turn_seat(room.id, match_id, GameKind::PusoyDos, player_id).await?;

        let state = parse_state(&game_match)?;
        let snapshots = seat_snapshots(&seats);

        let (next_state, trick_cleared) = match apply_pass(state, &snapshots, acting_seat.id) {
            Ok(res) => res,
            Err(PlayError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => invalid!("pass" => err.to_string()),
        };

        let next_seat_id = next_state.public.current_seat_id;
        let state_json = serde_json::to_value(&next_state)
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
        update!(game_match {
            state: state_json,
            current_seat_id: next_seat_id,
        })
        .await?;

        Ok::<_, laravel::Error>(MatchUpdated {
            code: room_code.clone(),
            match_id: game_match.id,
            status: "active".into(),
            reason: if trick_cleared { "trick_cleared" } else { "passed" }.into(),
        })
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub(super) async fn skip_in_tx(
    room_code: &str,
    mut game_match: GameMatch,
    seats: &[Seat],
    seat_id: u64,
) -> laravel::Result<MatchUpdated> {
    let state = parse_state(&game_match)?;
    if state.public.finished_seat_ids.contains(&seat_id) {
        laravel::abort!(422, "That seat has already finished the match.");
    }
    let snapshots = seat_snapshots(seats);
    let (next_state, trick_cleared) = apply_skip(state, &snapshots, seat_id);
    let next_seat_id = next_state.public.current_seat_id;
    let state_json = serde_json::to_value(&next_state)
        .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
    update!(game_match {
        state: state_json,
        current_seat_id: next_seat_id,
    })
    .await?;

    Ok(MatchUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        status: "active".into(),
        reason: if trick_cleared { "trick_cleared" } else { "seat_skipped" }.into(),
    })
}

pub(super) async fn forfeit_in_tx(
    room_code: &str,
    game_match: GameMatch,
    seats: &[Seat],
    seat_id: u64,
) -> laravel::Result<Option<MatchUpdated>> {
    let state = parse_state(&game_match)?;
    let snapshots = seat_snapshots(seats);
    let outcome = apply_forfeit(state, &snapshots, seat_id);
    let reason = if outcome.trick_cleared {
        "trick_cleared"
    } else {
        "seat_forfeited"
    };

    let event = commit_outcome_in_tx(
        room_code,
        game_match,
        outcome.state,
        outcome.completed,
        outcome.winner_player_id,
        &outcome.standings,
        None,
        reason,
    )
    .await?;

    Ok(Some(event))
}

#[allow(clippy::too_many_arguments)]
async fn commit_outcome_in_tx(
    room_code: &str,
    mut game_match: GameMatch,
    next_state: PusoyDosState,
    completed: bool,
    winner_player_id: Option<u64>,
    standings: &[StandingEntry],
    exited_seat: Option<&StandingEntry>,
    active_reason: &str,
) -> laravel::Result<MatchUpdated> {
    let state_json = serde_json::to_value(&next_state)
        .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;

    if completed {
        let now = laravel::now().timestamp();
        let seat_updates: Vec<SeatFinalization> = standings
            .iter()
            .map(|entry| SeatFinalization {
                seat_id: entry.seat_id,
                placement: entry.placement,
                outcome: entry.outcome,
                cards_remaining: Some(entry.cards_remaining as i32),
            })
            .collect();

        return complete_match_in_tx(
            room_code,
            &mut game_match,
            state_json,
            winner_player_id,
            &seat_updates,
            now,
        )
        .await;
    }

    if let Some(exited) = exited_seat {
        let mut seat = Seat::find_or_fail(exited.seat_id).await?;
        update!(seat {
            placement: Some(exited.placement),
            outcome: Some(exited.outcome),
            cards_remaining: Some(exited.cards_remaining as i32),
        })
        .await?;
    }

    let next_seat_id = next_state.public.current_seat_id;
    update!(game_match {
        state: state_json,
        current_seat_id: next_seat_id,
    })
    .await?;

    Ok(MatchUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        status: "active".into(),
        reason: active_reason.into(),
    })
}

fn seat_snapshots(seats: &[Seat]) -> Vec<SeatSnapshot> {
    seats
        .iter()
        .map(|s| SeatSnapshot {
            id: s.id,
            player_id: s.player_id,
            status: s.status,
        })
        .collect()
}
