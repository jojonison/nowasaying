use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use crate::events::MatchUpdated;
use crate::games::pusoy_dos::{PusoyDosState, SeatSnapshot, apply_forfeit, apply_skip};
use crate::games::tongits::{
    TongitsPhase, TongitsState, apply_forfeit as apply_tongits_forfeit, apply_skip as apply_tongits_skip,
};
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::http::handlers::{room_memberships, rooms, tongits, wordy};
use crate::models::{GameKind, GameMatch, MatchStatus, Player, Room, RoomPolicy, Seat, SeatStatus};

#[laravel::input]
#[validate(authenticated)]
pub struct ForfeitSeatInput {
    #[serde(default)]
    pub kick: bool,
}

pub async fn skip(
    Params((raw_code, seat_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room = load_managed_room(&raw_code, &player).await?;
    let room_code = room.code.clone();
    let room_id = room.id;

    db::transaction(async |_| {
        let (mut game_match, seats, seat_idx) = load_locked_active_seat(room_id, seat_id).await?;
        let mut reason = "seat_skipped";
        if game_match.game == GameKind::PusoyDos {
            let state: PusoyDosState = serde_json::from_value(game_match.state.clone())
                .map_err(|err| laravel::Error::msg(format!("Corrupt Pusoy Dos state: {err}")))?;
            if state.public.finished_seat_ids.contains(&seat_id) {
                laravel::abort!(422, "That seat has already finished the match.");
            }
            let snapshots: Vec<SeatSnapshot> = seats
                .iter()
                .map(|s| SeatSnapshot {
                    id: s.id,
                    player_id: s.player_id,
                    status: s.status,
                })
                .collect();
            let (next_state, trick_cleared) = apply_skip(state, &snapshots, seat_id);
            let next_seat_id = next_state.public.current_seat_id;
            let state_json = serde_json::to_value(&next_state)
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
            update!(game_match {
                state: state_json,
                current_seat_id: next_seat_id,
            })
            .await?;
            if trick_cleared {
                reason = "trick_cleared";
            }
        } else if game_match.game == GameKind::Tongits {
            let state: TongitsState = serde_json::from_value(game_match.state.clone())
                .map_err(|err| laravel::Error::msg(format!("Corrupt Tongits state: {err}")))?;
            let prev_phase = state.public.phase;
            if prev_phase == TongitsPhase::HandOver {
                laravel::abort!(422, "Cannot skip turns between Tongits hands.");
            }
            let next_state = apply_tongits_skip(state, seat_id);
            let next_seat_id = next_state.public.current_seat_id;
            let state_json = serde_json::to_value(&next_state)
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;

            if !matches!(prev_phase, TongitsPhase::HandOver | TongitsPhase::Completed)
                && matches!(
                    next_state.public.phase,
                    TongitsPhase::HandOver | TongitsPhase::Completed
                )
            {
                tongits::persist_hand_records(game_match.id, &next_state).await?;
            }

            if next_state.public.phase == TongitsPhase::Completed {
                let now = laravel::now().timestamp();
                for entry in &next_state.public.standings {
                    let mut s = Seat::find_or_fail(entry.seat_id).await?;
                    update!(s {
                        placement: Some(entry.placement),
                        outcome: Some(&entry.outcome),
                    })
                    .await?;
                }
                update!(game_match {
                    status: MatchStatus::Completed,
                    state: state_json,
                    current_seat_id: None::<u64>,
                    winner_player_id: next_state.public.winner_player_id,
                    ended_at: Some(now),
                })
                .await?;
                reason = "completed";
            } else {
                update!(game_match {
                    state: state_json,
                    current_seat_id: next_seat_id,
                })
                .await?;
                if next_state.public.phase == TongitsPhase::HandOver {
                    reason = "hand_over";
                }
            }
        } else if game_match.game == GameKind::Wordy {
            laravel::abort!(422, "Wordy rounds are simultaneous and cannot skip turns.");
        } else if let Some(next_id) = next_active_seat_id(&seats, seat_idx) {
            update!(game_match {
                current_seat_id: Some(next_id),
            })
            .await?;
        }

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: if reason == "completed" { "completed" } else { "active" }.into(),
            reason: reason.into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn forfeit(
    Params((raw_code, seat_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    rack_generator: Inject<dyn RackGenerator>,
    Valid(form): Valid<ForfeitSeatInput>,
) -> laravel::Result<Redirect> {
    let kick = form.kick;
    let room = load_managed_room(&raw_code, &player).await?;
    let room_code = room.code.clone();
    let room_id = room.id;

    let target_player_id = db::transaction(async |_| {
        let (mut game_match, seats, seat_idx) = load_locked_active_seat(room_id, seat_id).await?;
        let target_player_id = seats[seat_idx].player_id;
        let was_current = game_match.current_seat_id == Some(seat_id);
        let fallback_next_seat_id = if was_current {
            next_active_seat_id(&seats, seat_idx)
        } else {
            game_match.current_seat_id
        };

        let pusoy_dos_state = if game_match.game == GameKind::PusoyDos {
            let state: PusoyDosState = serde_json::from_value(game_match.state.clone())
                .map_err(|err| laravel::Error::msg(format!("Corrupt Pusoy Dos state: {err}")))?;
            if state.public.finished_seat_ids.contains(&seat_id) {
                laravel::abort!(422, "That seat has already finished the match.");
            }
            Some(state)
        } else {
            None
        };

        let mut seat = Seat::find_or_fail(seat_id).await?;
        update!(seat {
            status: SeatStatus::Forfeited,
            outcome: Some("forfeited"),
        })
        .await?;

        if let Some(state) = pusoy_dos_state {
            let snapshots: Vec<SeatSnapshot> = seats
                .iter()
                .map(|s| SeatSnapshot {
                    id: s.id,
                    player_id: s.player_id,
                    status: if s.id == seat_id {
                        SeatStatus::Forfeited
                    } else {
                        s.status
                    },
                })
                .collect();
            let outcome = apply_forfeit(state, &snapshots, seat_id);
            let state_json = serde_json::to_value(&outcome.state)
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;

            if outcome.completed {
                let now = laravel::now().timestamp();
                for entry in &outcome.standings {
                    let mut s = Seat::find_or_fail(entry.seat_id).await?;
                    update!(s {
                        placement: Some(entry.placement),
                        outcome: Some(&entry.outcome),
                    })
                    .await?;
                }
                update!(game_match {
                    status: MatchStatus::Completed,
                    state: state_json,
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
                update!(game_match {
                    state: state_json,
                    current_seat_id: outcome.state.public.current_seat_id,
                })
                .await?;

                MatchUpdated {
                    code: room_code,
                    match_id: game_match.id,
                    status: "active".into(),
                    reason: if outcome.trick_cleared {
                        "trick_cleared"
                    } else {
                        "seat_forfeited"
                    }
                    .into(),
                }
                .dispatch()
                .await?;
            }
        } else if game_match.game == GameKind::Wordy {
            wordy::handle_forfeit_in_tx(
                &room_code,
                &mut game_match,
                target_player_id,
                &*wordlist,
                &*rack_generator,
            )
            .await?;
            if game_match.status == MatchStatus::Active {
                if was_current {
                    update!(game_match {
                        current_seat_id: fallback_next_seat_id,
                    })
                    .await?;
                }

                // `wordy::handle_forfeit_in_tx` already dispatches `MatchUpdated` when completing.
                MatchUpdated {
                    code: room_code,
                    match_id: game_match.id,
                    status: "active".into(),
                    reason: "seat_forfeited".into(),
                }
                .dispatch()
                .await?;
            }
        } else if game_match.game == GameKind::Tongits {
            let state: TongitsState = serde_json::from_value(game_match.state.clone())
                .map_err(|err| laravel::Error::msg(format!("Corrupt Tongits state: {err}")))?;
            let prev_phase = state.public.phase;
            let next_state = apply_tongits_forfeit(state, seat_id);
            let state_json = serde_json::to_value(&next_state)
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;

            if !matches!(prev_phase, TongitsPhase::HandOver | TongitsPhase::Completed)
                && matches!(
                    next_state.public.phase,
                    TongitsPhase::HandOver | TongitsPhase::Completed
                )
            {
                tongits::persist_hand_records(game_match.id, &next_state).await?;
            }

            if next_state.public.phase == TongitsPhase::Completed {
                let now = laravel::now().timestamp();
                for entry in &next_state.public.standings {
                    let mut s = Seat::find_or_fail(entry.seat_id).await?;
                    update!(s {
                        placement: Some(entry.placement),
                        outcome: Some(&entry.outcome),
                    })
                    .await?;
                }
                update!(game_match {
                    status: MatchStatus::Completed,
                    state: state_json,
                    current_seat_id: None::<u64>,
                    winner_player_id: next_state.public.winner_player_id,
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
                    current_seat_id: next_state.public.current_seat_id,
                })
                .await?;

                MatchUpdated {
                    code: room_code,
                    match_id: game_match.id,
                    status: "active".into(),
                    reason: if next_state.public.phase == TongitsPhase::HandOver {
                        "hand_over"
                    } else {
                        "seat_forfeited"
                    }
                    .into(),
                }
                .dispatch()
                .await?;
            }
        } else {
            if was_current {
                update!(game_match {
                    current_seat_id: fallback_next_seat_id,
                })
                .await?;
            }

            MatchUpdated {
                code: room_code,
                match_id: game_match.id,
                status: "active".into(),
                reason: "seat_forfeited".into(),
            }
            .dispatch()
            .await?;
        }
        Ok::<_, laravel::Error>(target_player_id)
    })
    .await?;

    if kick && target_player_id != room.host_id {
        room_memberships::remove_member(&room, target_player_id).await?;
    }

    Ok(redirect!(rooms::show, room.code))
}

async fn load_managed_room(raw_code: &str, player: &Authenticated<Player>) -> laravel::Result<Room> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;
    Ok(room)
}

async fn load_locked_active_seat(room_id: u64, seat_id: u64) -> laravel::Result<(GameMatch, Vec<Seat>, usize)> {
    let Some(game_match) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room_id) & GameMatch::status.eq(MatchStatus::Active))
        .order_by(GameMatch::id.desc())
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "No active match in this room.");
    };
    if game_match.status != MatchStatus::Active {
        laravel::abort!(404, "Match is not active.");
    }

    let seats = game_match.seats_in_order().await?;
    let Some(idx) = seats.iter().position(|s| s.id == seat_id) else {
        laravel::abort!(404, "Seat not found in active match.");
    };

    Ok((game_match, seats, idx))
}

fn next_active_seat_id(seats: &[Seat], current_idx: usize) -> Option<u64> {
    if seats.is_empty() {
        return None;
    }
    for offset in 1..=seats.len() {
        let candidate = &seats[(current_idx + offset) % seats.len()];
        if candidate.status == SeatStatus::Active && candidate.id != seats[current_idx].id {
            return Some(candidate.id);
        }
    }
    None
}
