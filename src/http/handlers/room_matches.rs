use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::events::MatchUpdated;
use crate::games::cards::{DeckShuffler, standard_deck};
use crate::games::pusoy_dos::{PusoyDosRules, deal_game};
use crate::games::tongits::{SeatSnapshot as TongitsSeatSnapshot, deal_tongits, select_tongits_players};
use crate::games::wordy::RackGenerator;
use crate::http::handlers::{room_settings, rooms, wordy};
use crate::models::{
    GameKind, GameMatch, MatchStatus, Player, Room, RoomMembership, RoomMembershipRole, RoomPolicy, Seat, SeatStatus,
};

pub async fn store(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    shuffler: Inject<dyn DeckShuffler>,
    rack_generator: Inject<dyn RackGenerator>,
    Valid(form): Valid<room_settings::UpdateRoomSettings>,
) -> laravel::Result<Redirect> {
    let Some(mut room) = Room::find_open_by_code(&raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;

    if room.active_match().await?.is_some() {
        invalid!("match" => "A match is already active in this room.");
    }

    if form.selected_game.present().is_some() || form.settings.present().is_some() {
        let (selected_game, settings) = room_settings::apply_settings_update(&room, &form);
        update!(room {
            selected_game,
            settings
        })
        .await?;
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
    let tongits_jackpot_mode = room.settings.tongits.jackpot_mode;
    let wordy_settings = room.settings.wordy.clone();

    let (ordered_memberships, tongits_dealer_idx) = if game == GameKind::Tongits {
        let member_ids: Vec<u64> = memberships.iter().map(|m| m.player_id).collect();
        let last_tongits = GameMatch::query()
            .filter(
                GameMatch::room_id.eq(room_id)
                    & GameMatch::game.eq(GameKind::Tongits)
                    & GameMatch::status.eq(MatchStatus::Completed),
            )
            .order_by(GameMatch::id.desc())
            .first()
            .await?;
        let last_seated_ids = match last_tongits.as_ref() {
            Some(m) => Some(
                m.seats_in_order()
                    .await?
                    .into_iter()
                    .map(|s| s.player_id)
                    .collect::<Vec<_>>(),
            ),
            None => None,
        };
        let last_winner_id = last_tongits.as_ref().and_then(|m| m.winner_player_id);

        let (selected_ids, dealer_idx) =
            select_tongits_players(&member_ids, last_seated_ids.as_deref(), last_winner_id, max_players);

        let mut reordered = Vec::with_capacity(memberships.len());
        for pid in &selected_ids {
            if let Some(m) = memberships.iter().find(|m| m.player_id == *pid) {
                reordered.push(m.clone());
            }
        }
        for m in memberships {
            if !selected_ids.contains(&m.player_id) {
                reordered.push(m);
            }
        }
        (reordered, dealer_idx)
    } else {
        (memberships, 0)
    };

    let seated_player_ids: Vec<u64> = ordered_memberships
        .iter()
        .take(max_players)
        .map(|m| m.player_id)
        .collect();

    let mut prepared_deck = if matches!(game, GameKind::PusoyDos | GameKind::Tongits) {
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
        let mut tongits_seats = Vec::new();
        for (idx, mut membership) in ordered_memberships.into_iter().enumerate() {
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
                tongits_seats.push(TongitsSeatSnapshot {
                    id: seat.id,
                    player_id: seat.player_id,
                    status: seat.status,
                });
            } else if membership.role != RoomMembershipRole::Spectator {
                update!(membership {
                    role: RoomMembershipRole::Spectator
                })
                .await?;
            }
        }

        if let Some(deck) = prepared_deck.take() {
            if game == GameKind::PusoyDos {
                let dealt = deal_game(&seat_ids, deck, &pusoy_rules)
                    .map_err(|err| laravel::Error::msg(format!("Failed to deal Pusoy Dos: {err}")))?;
                let state_json = serde_json::to_value(&dealt)
                    .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
                update!(game_match {
                    state: state_json,
                    current_seat_id: dealt.public.current_seat_id,
                })
                .await?;
            } else {
                let dealer_seat_id = tongits_seats
                    .get(tongits_dealer_idx)
                    .or_else(|| tongits_seats.first())
                    .map(|s| s.id)
                    .ok_or_else(|| laravel::Error::msg("Cannot launch Tongits without seated players."))?;
                let dealt = deal_tongits(&tongits_seats, dealer_seat_id, deck, tongits_jackpot_mode)
                    .map_err(|err| laravel::Error::msg(format!("Failed to deal Tongits: {err}")))?;
                let state_json = serde_json::to_value(&dealt)
                    .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;
                update!(game_match {
                    state: state_json,
                    current_seat_id: dealt.public.current_seat_id,
                })
                .await?;
            }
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

    let room_code = room.code.clone();
    let room_id = room.id;
    db::transaction(async |_| {
        let Some(mut game_match) = GameMatch::query()
            .filter(
                GameMatch::id.eq(match_id) & GameMatch::room_id.eq(room_id) & GameMatch::status.eq(MatchStatus::Active),
            )
            .lock_for_update()
            .first()
            .await?
        else {
            laravel::abort!(404, "Active match not found in this room.");
        };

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
