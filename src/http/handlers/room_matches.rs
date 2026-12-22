use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::events::MatchUpdated;
use crate::games::cards::{DeckShuffler, standard_deck};
use crate::games::pusoy_dos::{PusoyDosRules, deal_game};
use crate::games::wordy::RackGenerator;
use crate::http::handlers::{rooms, wordy};
use crate::models::{
    GameKind, GameMatch, MatchStatus, Player, Room, RoomMembership, RoomMembershipRole, RoomPolicy, Seat, SeatStatus,
};

pub async fn store(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    shuffler: Inject<dyn DeckShuffler>,
    rack_generator: Inject<dyn RackGenerator>,
) -> laravel::Result<Redirect> {
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;

    if room.active_match().await?.is_some() {
        invalid!("match" => "A match is already active in this room.");
    }

    let memberships = RoomMembership::query()
        .filter(RoomMembership::room_id.eq(room.id))
        .order_by(RoomMembership::joined_at.asc())
        .order_by(RoomMembership::id.asc())
        .get()
        .await?;

    let min_players = room.selected_game.min_players();
    if memberships.len() < min_players {
        invalid!(
            "match" => format!(
                "{} needs at least {} players to start.",
                room.selected_game.label(),
                min_players
            )
        );
    }

    let max_players = room.selected_game.max_players();
    let room_id = room.id;
    let room_code = room.code.clone();
    let game = room.selected_game;
    let pusoy_rules = PusoyDosRules::from(&room.settings.pusoy_dos);
    let wordy_settings = room.settings.wordy.clone();
    let seated_player_ids: Vec<u64> = memberships.iter().take(max_players).map(|m| m.player_id).collect();

    let mut prepared_deck = if game == GameKind::PusoyDos {
        let mut deck = standard_deck();
        shuffler.shuffle(&mut deck);
        Some(deck)
    } else {
        None
    };

    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let initial_state = if game == GameKind::Wordy {
            wordy::initial_match_state(
                &seated_player_ids,
                wordy_settings,
                now.as_millisecond(),
                &*rack_generator,
            )?
        } else {
            json!({
                "public": {
                    "phase": "ready",
                    "game": game,
                    "events": [],
                },
                "private": {},
            })
        };

        let mut game_match = create!(GameMatch {
            room_id,
            game,
            status: MatchStatus::Active,
            state: initial_state,
            current_seat_id: None::<u64>,
            winner_player_id: None::<u64>,
            started_at: now,
            ended_at: None::<laravel::time::Timestamp>,
        })
        .await?;

        let mut seat_ids = Vec::new();
        for (idx, mut membership) in memberships.into_iter().enumerate() {
            if idx < max_players {
                if membership.role != RoomMembershipRole::Seated {
                    update!(membership {
                        role: RoomMembershipRole::Seated
                    })
                    .await?;
                }
                let seat = create!(Seat {
                    match_id: game_match.id,
                    player_id: membership.player_id,
                    seat_order: idx as i32,
                    status: SeatStatus::Active,
                    placement: None::<i32>,
                    outcome: None::<String>,
                })
                .await?;
                seat_ids.push(seat.id);
            } else if membership.role != RoomMembershipRole::Spectator {
                update!(membership {
                    role: RoomMembershipRole::Spectator
                })
                .await?;
            }
        }

        if let Some(deck) = prepared_deck.take() {
            let dealt = deal_game(&seat_ids, deck, &pusoy_rules)
                .map_err(|err| laravel::Error::msg(format!("Failed to deal Pusoy Dos: {err}")))?;
            let state_json = serde_json::to_value(&dealt)
                .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
            update!(game_match {
                state: state_json,
                current_seat_id: dealt.public.current_seat_id,
            })
            .await?;
        } else if let Some(&seat_id) = seat_ids.first() {
            update!(game_match {
                current_seat_id: Some(seat_id)
            })
            .await?;
        }

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: "active".into(),
            reason: "launched".into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn abort(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;

    let Some(mut game_match) = GameMatch::query()
        .filter(GameMatch::id.eq(match_id) & GameMatch::room_id.eq(room.id) & GameMatch::status.eq(MatchStatus::Active))
        .first()
        .await?
    else {
        laravel::abort!(404, "Active match not found in this room.");
    };

    let room_code = room.code.clone();
    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        update!(game_match {
            status: MatchStatus::Aborted,
            current_seat_id: None::<u64>,
            ended_at: Some(now),
        })
        .await?;

        MatchUpdated {
            code: room_code,
            match_id: game_match.id,
            status: "aborted".into(),
            reason: "aborted".into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(redirect!(rooms::show, room.code))
}
