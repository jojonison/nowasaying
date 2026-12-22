mod projections;
mod pusoy_dos;
mod tongits;
mod wordy;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::rooms::{self, RoomSettingsPatch};
use crate::events::MatchUpdated;
use crate::games::cards::{Card, DeckShuffler, standard_deck};
use crate::games::pusoy_dos::{PusoyDosRules, deal_game};
use crate::games::tongits::{SeatSnapshot as TongitsSeatSnapshot, deal_tongits, select_tongits_players};
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::models::{
    GameKind, GameMatch, MatchStatus, Player, RoomMembership, RoomMembershipRole, Seat, SeatOutcome, SeatStatus,
};

pub use projections::{
    ActiveMatchPayload, ActiveMatchProjection, CompletedMatchProjection, SeatView, project_active,
    project_last_completed,
};
pub use tongits::TongitsTurnAction;
pub use wordy::{WordyReadyOutcome, WordySubmitOutcome, WordySyncOutcome, advance_if_due};

#[derive(Clone, Debug)]
pub(super) struct SeatFinalization {
    pub seat_id: u64,
    pub placement: i32,
    pub outcome: SeatOutcome,
    pub cards_remaining: Option<i32>,
}

pub async fn launch(
    raw_code: &str,
    player: &Authenticated<Player>,
    settings_patch: &RoomSettingsPatch,
    shuffler: &dyn DeckShuffler,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<String> {
    let mut room = rooms::require_managed_room(raw_code, player).await?;

    if room.active_match().await?.is_some() {
        invalid!("match" => "A match is already active in this room.");
    }

    let room_code = room.code.clone();
    let event = db::transaction(async |_| {
        rooms::apply_settings_in_tx(&mut room, settings_patch).await?;

        let memberships = RoomMembership::query()
            .filter(RoomMembership::room_id.eq(room.id))
            .order_by(RoomMembership::joined_at.asc())
            .order_by(RoomMembership::id.asc())
            .get()
            .await?;

        let game = room.selected_game;
        let min_players = game.min_players();
        if memberships.len() < min_players {
            invalid!(
                "match" => format!(
                    "{} needs at least {} players to start.",
                    game.label(),
                    min_players
                )
            );
        }

        let max_players = game.max_players();
        let (ordered_memberships, tongits_dealer_idx) = match game {
            GameKind::Tongits => order_tongits_memberships(room.id, memberships, max_players).await?,
            GameKind::Wordy | GameKind::PusoyDos => (memberships, 0),
        };

        let seated_player_ids: Vec<u64> = ordered_memberships
            .iter()
            .take(max_players)
            .map(|m| m.player_id)
            .collect();

        let now = laravel::now().timestamp();
        let initial_state = match game {
            GameKind::Wordy => wordy::initial_state_json(
                &seated_player_ids,
                room.settings.wordy.clone(),
                now.as_millisecond(),
                rack_generator,
            )?,
            GameKind::PusoyDos | GameKind::Tongits => json!({}),
        };

        let mut game_match = create!(GameMatch {
            room_id: room.id,
            game,
            status: MatchStatus::Active,
            state: initial_state,
            current_seat_id: None::<u64>,
            winner_player_id: None::<u64>,
            started_at: now,
            ended_at: None::<Timestamp>,
        })
        .await?;

        let mut seat_ids = Vec::with_capacity(seated_player_ids.len());
        let mut tongits_seats = Vec::with_capacity(seated_player_ids.len());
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
                    outcome: None::<SeatOutcome>,
                    cards_remaining: None::<i32>,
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

        match game {
            GameKind::Wordy => {
                if let Some(&first_seat_id) = seat_ids.first() {
                    update!(game_match {
                        current_seat_id: Some(first_seat_id)
                    })
                    .await?;
                }
            }
            GameKind::PusoyDos => {
                let mut deck = standard_deck();
                shuffler.shuffle(&mut deck);
                let rules = PusoyDosRules::from(&room.settings.pusoy_dos);
                let dealt = deal_game(&seat_ids, deck, &rules)
                    .map_err(|err| laravel::Error::msg(format!("Failed to deal Pusoy Dos: {err}")))?;
                let state_json = serde_json::to_value(&dealt)
                    .map_err(|err| laravel::Error::msg(format!("Failed to serialize Pusoy Dos state: {err}")))?;
                update!(game_match {
                    state: state_json,
                    current_seat_id: dealt.public.current_seat_id,
                })
                .await?;
            }
            GameKind::Tongits => {
                let mut deck = standard_deck();
                shuffler.shuffle(&mut deck);
                let dealer_seat_id = tongits_seats
                    .get(tongits_dealer_idx)
                    .or_else(|| tongits_seats.first())
                    .map(|s| s.id)
                    .ok_or_else(|| laravel::Error::msg("Cannot launch Tongits without seated players."))?;
                let dealt = deal_tongits(&tongits_seats, dealer_seat_id, deck, room.settings.tongits.jackpot_mode)
                    .map_err(|err| laravel::Error::msg(format!("Failed to deal Tongits: {err}")))?;
                let state_json = serde_json::to_value(&dealt)
                    .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;
                update!(game_match {
                    state: state_json,
                    current_seat_id: dealt.public.current_seat_id,
                })
                .await?;
            }
        }

        Ok::<_, laravel::Error>(MatchUpdated {
            code: room_code.clone(),
            match_id: game_match.id,
            status: "active".into(),
            reason: "launched".into(),
        })
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub async fn abort(raw_code: &str, match_id: u64, player: &Authenticated<Player>) -> laravel::Result<String> {
    let room = rooms::require_managed_room(raw_code, player).await?;
    let room_code = room.code.clone();
    let room_id = room.id;

    let event = db::transaction(async |_| {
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

        Ok::<_, laravel::Error>(MatchUpdated {
            code: room_code.clone(),
            match_id: game_match.id,
            status: "aborted".into(),
            reason: "aborted".into(),
        })
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub async fn skip_seat(raw_code: &str, seat_id: u64, player: &Authenticated<Player>) -> laravel::Result<String> {
    let room = rooms::require_managed_room(raw_code, player).await?;
    let room_code = room.code.clone();
    let room_id = room.id;

    let event = db::transaction(async |_| {
        let (game_match, seats, _seat_idx) = lock_active_match_by_seat(room_id, seat_id).await?;
        match game_match.game {
            GameKind::Wordy => laravel::abort!(422, "Wordy rounds are simultaneous and cannot skip turns."),
            GameKind::PusoyDos => pusoy_dos::skip_in_tx(&room_code, game_match, &seats, seat_id).await,
            GameKind::Tongits => tongits::skip_in_tx(&room_code, game_match, seat_id).await,
        }
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub async fn forfeit_seat(
    raw_code: &str,
    seat_id: u64,
    player: &Authenticated<Player>,
    kick: bool,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<String> {
    let room = rooms::require_managed_room(raw_code, player).await?;
    let room_code = room.code.clone();
    let room_id = room.id;
    let host_id = room.host_id;

    let (match_event, room_event) = db::transaction(async |_| {
        let (game_match, mut seats, seat_idx) = lock_active_match_by_seat(room_id, seat_id).await?;
        let target_player_id = seats[seat_idx].player_id;

        if game_match.game == GameKind::PusoyDos {
            pusoy_dos::ensure_seat_not_finished(&game_match, seat_id)?;
        }

        let mut seat = Seat::find_or_fail(seat_id).await?;
        update!(seat {
            status: SeatStatus::Forfeited,
            outcome: Some(SeatOutcome::Forfeited),
        })
        .await?;
        seats[seat_idx].status = SeatStatus::Forfeited;

        let match_event = match game_match.game {
            GameKind::Wordy => {
                wordy::forfeit_in_tx(&room_code, game_match, target_player_id, wordlist, rack_generator).await?
            }
            GameKind::PusoyDos => pusoy_dos::forfeit_in_tx(&room_code, game_match, &seats, seat_id).await?,
            GameKind::Tongits => tongits::forfeit_in_tx(&room_code, game_match, seat_id).await?,
        };

        let room_event = if kick && target_player_id != host_id {
            rooms::remove_player_in_tx(room_id, target_player_id).await?
        } else {
            None
        };

        Ok::<_, laravel::Error>((match_event, room_event))
    })
    .await?;

    if let Some(event) = match_event {
        event.dispatch().await?;
    }
    if let Some(event) = room_event {
        event.dispatch().await?;
    }

    Ok(room_code)
}

pub async fn wordy_submit(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    word: &str,
    lock: bool,
    wordlist: &dyn Wordlist,
) -> laravel::Result<WordySubmitOutcome> {
    wordy::submit(raw_code, match_id, player_id, word, lock, wordlist).await
}

pub async fn wordy_ready(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<WordyReadyOutcome> {
    wordy::ready(raw_code, match_id, player_id, rack_generator).await
}

pub async fn wordy_sync(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<WordySyncOutcome> {
    wordy::sync(raw_code, match_id, player_id, wordlist, rack_generator).await
}

pub async fn pusoy_dos_play(raw_code: &str, match_id: u64, player_id: u64, cards: &[Card]) -> laravel::Result<String> {
    pusoy_dos::play(raw_code, match_id, player_id, cards).await
}

pub async fn pusoy_dos_pass(raw_code: &str, match_id: u64, player_id: u64) -> laravel::Result<String> {
    pusoy_dos::pass(raw_code, match_id, player_id).await
}

pub async fn tongits_turn_action(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    action: TongitsTurnAction,
) -> laravel::Result<String> {
    tongits::turn_action(raw_code, match_id, player_id, action).await
}

pub async fn tongits_fight_response(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    decision: &str,
) -> laravel::Result<String> {
    tongits::fight_response(raw_code, match_id, player_id, decision).await
}

pub async fn tongits_next_hand(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    shuffler: &dyn DeckShuffler,
) -> laravel::Result<String> {
    tongits::next_hand(raw_code, match_id, player_id, shuffler).await
}

pub(super) async fn lock_active_match(
    room_id: u64,
    match_id: u64,
    expected_game: GameKind,
) -> laravel::Result<(GameMatch, Vec<Seat>)> {
    let Some(game_match) = GameMatch::query()
        .filter(
            GameMatch::id.eq(match_id)
                & GameMatch::room_id.eq(room_id)
                & GameMatch::game.eq(expected_game)
                & GameMatch::status.eq(MatchStatus::Active),
        )
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "Active {} match not found in this room.", expected_game.label());
    };

    let seats = game_match.seats_in_order().await?;
    Ok((game_match, seats))
}

pub(super) async fn lock_active_turn_seat(
    room_id: u64,
    match_id: u64,
    expected_game: GameKind,
    player_id: u64,
) -> laravel::Result<(GameMatch, Vec<Seat>, Seat)> {
    let (game_match, seats) = lock_active_match(room_id, match_id, expected_game).await?;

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

pub(super) async fn lock_active_match_by_seat(
    room_id: u64,
    seat_id: u64,
) -> laravel::Result<(GameMatch, Vec<Seat>, usize)> {
    let Some(game_match) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room_id) & GameMatch::status.eq(MatchStatus::Active))
        .order_by(GameMatch::id.desc())
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "No active match in this room.");
    };

    let seats = game_match.seats_in_order().await?;
    let Some(idx) = seats.iter().position(|s| s.id == seat_id) else {
        laravel::abort!(404, "Seat not found in active match.");
    };

    Ok((game_match, seats, idx))
}

pub(super) async fn complete_match_in_tx(
    room_code: &str,
    game_match: &mut GameMatch,
    state_json: serde_json::Value,
    winner_player_id: Option<u64>,
    seat_updates: &[SeatFinalization],
    now: Timestamp,
) -> laravel::Result<MatchUpdated> {
    for entry in seat_updates {
        let mut seat = Seat::find_or_fail(entry.seat_id).await?;
        if let Some(cards_remaining) = entry.cards_remaining {
            update!(seat {
                placement: Some(entry.placement),
                outcome: Some(entry.outcome),
                cards_remaining: Some(cards_remaining),
            })
            .await?;
        } else {
            update!(seat {
                placement: Some(entry.placement),
                outcome: Some(entry.outcome),
            })
            .await?;
        }
    }

    update!(game_match {
        status: MatchStatus::Completed,
        state: state_json,
        current_seat_id: None::<u64>,
        winner_player_id,
        ended_at: Some(now),
    })
    .await?;

    Ok(MatchUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        status: "completed".into(),
        reason: "completed".into(),
    })
}

async fn order_tongits_memberships(
    room_id: u64,
    memberships: Vec<RoomMembership>,
    max_players: usize,
) -> laravel::Result<(Vec<RoomMembership>, usize)> {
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
    Ok((reordered, dealer_idx))
}
