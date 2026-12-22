use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use crate::events::MatchUpdated;
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::http::handlers::{room_memberships, rooms, wordy};
use crate::models::{GameKind, GameMatch, MatchStatus, Player, Room, RoomPolicy, Seat, SeatStatus};

pub async fn skip(
    Params((raw_code, seat_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let (room, mut game_match, seats, seat_idx) = load_active_seat(&raw_code, seat_id, &player).await?;
    let next_seat_id = next_active_seat_id(&seats, seat_idx);
    let room_code = room.code.clone();

    db::transaction(async |_| {
        if let Some(next_id) = next_seat_id {
            update!(game_match {
                current_seat_id: Some(next_id),
            })
            .await?;
        }

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: "active".into(),
            reason: "seat_skipped".into(),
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
    request: Request,
) -> laravel::Result<Redirect> {
    let kick = request
        .json::<serde_json::Value>()
        .ok()
        .and_then(|v| v.get("kick").and_then(|k| k.as_bool()))
        .unwrap_or(false);

    let (room, mut game_match, seats, seat_idx) = load_active_seat(&raw_code, seat_id, &player).await?;
    let target_player_id = seats[seat_idx].player_id;
    let was_current = game_match.current_seat_id == Some(seat_id);
    let next_seat_id = if was_current {
        next_active_seat_id(&seats, seat_idx)
    } else {
        game_match.current_seat_id
    };
    let room_code = room.code.clone();

    db::transaction(async |_| {
        let mut seat = Seat::find_or_fail(seat_id).await?;
        update!(seat {
            status: SeatStatus::Forfeited,
            outcome: Some("forfeited"),
        })
        .await?;

        if game_match.game == GameKind::Wordy {
            wordy::handle_forfeit_in_tx(
                &room_code,
                &mut game_match,
                target_player_id,
                &*wordlist,
                &*rack_generator,
            )
            .await?;
        }
        if was_current && game_match.status == MatchStatus::Active {
            update!(game_match {
                current_seat_id: next_seat_id,
            })
            .await?;
        }

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: if game_match.status == MatchStatus::Completed {
                "completed"
            } else {
                "active"
            }
            .into(),
            reason: "seat_forfeited".into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    if kick && target_player_id != room.host_id {
        room_memberships::remove_member(&room, target_player_id).await?;
    }

    Ok(redirect!(rooms::show, room.code))
}

async fn load_active_seat(
    raw_code: &str,
    seat_id: u64,
    player: &Authenticated<Player>,
) -> laravel::Result<(Room, GameMatch, Vec<Seat>, usize)> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;

    let Some(game_match) = room.active_match().await? else {
        laravel::abort!(404, "No active match in this room.");
    };
    if game_match.status != MatchStatus::Active {
        laravel::abort!(404, "Match is not active.");
    }

    let seats = game_match.seats_in_order().await?;
    let Some(idx) = seats.iter().position(|s| s.id == seat_id) else {
        laravel::abort!(404, "Seat not found in active match.");
    };

    Ok((room, game_match, seats, idx))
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
