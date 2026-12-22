use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::events::RoomUpdated;
use crate::games::cards::Card;
use crate::games::pusoy_dos::{PusoyDosPublicState, sort_hand};
use crate::games::tongits::{SecretMeld, TongitsPublicState, sort_tongits_hand};
use crate::games::wordy::{RackGenerator, Wordlist, WordyMySubmission, WordyPublicState};
use crate::http::handlers::{welcome, wordy};
use crate::models::{
    GameKind, GameMatch, MatchStatus, Player, PlayerSummary, RECENT_ROOM_MESSAGES_LIMIT, Room, RoomMembership,
    RoomMembershipRole, RoomMessage, RoomSettings, RoomStatus, Seat, SeatStatus,
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedStandingView {
    pub seat_id: u64,
    pub player_id: u64,
    pub username: String,
    pub placement: i32,
    pub outcome: String,
    pub cards_remaining: usize,
    pub highest_card: Option<Card>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedPusoyDosView {
    pub match_id: u64,
    pub winner_player_id: Option<u64>,
    pub standings: Vec<CompletedStandingView>,
    pub ended_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedTongitsStandingView {
    pub seat_id: u64,
    pub player_id: u64,
    pub username: String,
    pub placement: i32,
    pub outcome: String,
    pub hand_count: usize,
    pub deadwood: u32,
    pub is_burned: bool,
    pub secret_melds: Vec<SecretMeld>,
    pub deadwood_cards: Vec<Card>,
    pub revealed: bool,
    pub fight_role: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedTongitsView {
    pub match_id: u64,
    pub winner_player_id: Option<u64>,
    pub winner_username: Option<String>,
    pub win_method: Option<String>,
    pub win_reason: Option<String>,
    pub turn_count: u32,
    pub jackpot_mode: bool,
    pub hand_number: u32,
    pub streak_count: u32,
    pub standings: Vec<CompletedTongitsStandingView>,
    pub ended_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomDirectoryEntry {
    pub id: u64,
    pub code: String,
    pub host_username: String,
    pub player_count: usize,
    pub selected_game: GameKind,
    pub selected_game_label: &'static str,
    pub has_active_match: bool,
    pub active_match_game: Option<GameKind>,
    pub active_match_game_label: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMemberView {
    pub id: u64,
    pub player_id: u64,
    pub username: String,
    pub role: RoomMembershipRole,
    pub is_host: bool,
    pub joined_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatView {
    pub id: u64,
    pub player_id: u64,
    pub username: String,
    pub seat_order: i32,
    pub status: SeatStatus,
    pub placement: Option<i32>,
    pub outcome: Option<String>,
    pub is_current_turn: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMatchView {
    pub id: u64,
    pub game: GameKind,
    pub game_label: &'static str,
    pub status: MatchStatus,
    pub current_seat_id: Option<u64>,
    pub winner_player_id: Option<u64>,
    pub started_at: String,
    pub seats: Vec<SeatView>,
    pub state: serde_json::Value,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub id: u64,
    pub code: String,
    pub status: RoomStatus,
    pub host_id: u64,
    pub host: PlayerSummary,
    pub selected_game: GameKind,
    pub selected_game_label: &'static str,
    pub settings: RoomSettings,
    pub members: Vec<RoomMemberView>,
    pub active_match: Option<ActiveMatchView>,
    pub min_players: usize,
    pub max_players: usize,
}

pub async fn open_room_directory() -> laravel::Result<Vec<RoomDirectoryEntry>> {
    let rooms = Room::query()
        .with(Room::host)
        .with_count(Room::memberships)
        .filter(Room::status.eq(RoomStatus::Open))
        .order_by(Room::updated_at.desc())
        .get()
        .await?;

    let room_ids: Vec<u64> = rooms.iter().map(|r| r.id).collect();
    let active_matches = GameMatch::query()
        .filter(GameMatch::room_id.is_in(&room_ids) & GameMatch::status.eq(MatchStatus::Active))
        .order_by(GameMatch::id.desc())
        .get()
        .await?;
    let mut active_by_room = std::collections::HashMap::with_capacity(active_matches.len());
    for game_match in active_matches {
        active_by_room.entry(game_match.room_id).or_insert(game_match);
    }

    let mut entries = Vec::with_capacity(rooms.len());
    for room in rooms {
        let host_username = room.host.username.clone();
        let player_count = room.memberships.count() as usize;
        let active_match = active_by_room.get(&room.id);
        entries.push(RoomDirectoryEntry {
            id: room.id,
            code: room.code,
            host_username,
            player_count,
            selected_game: room.selected_game,
            selected_game_label: room.selected_game.label(),
            has_active_match: active_match.is_some(),
            active_match_game: active_match.map(|m| m.game),
            active_match_game_label: active_match.map(|m| m.game.label()),
        });
    }

    Ok(entries)
}

pub async fn store(player: Authenticated<Player>) -> laravel::Result<Redirect> {
    let code = db::transaction(async |_| {
        let code = Room::generate_unique_code().await?;
        let settings = RoomSettings::default();
        let room = create!(Room {
            code: &code,
            status: RoomStatus::Open,
            host_id: player.id,
            selected_game: GameKind::Wordy,
            settings,
        })
        .await?;

        let now = laravel::now().timestamp();
        create!(RoomMembership {
            room_id: room.id,
            player_id: player.id,
            role: RoomMembershipRole::Seated,
            joined_at: now,
        })
        .await?;

        RoomUpdated {
            code: room.code.clone(),
            reason: "created".into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(room.code)
    })
    .await?;

    Ok(redirect!(show, code))
}

pub async fn show(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    rack_generator: Inject<dyn RackGenerator>,
    request: Request,
) -> laravel::Result<Response> {
    let code = Room::normalize_code(&raw_code);
    let Some(room) = Room::query()
        .with(Room::host)
        .filter(Room::code.eq(&code) & Room::status.eq(RoomStatus::Open))
        .first()
        .await?
    else {
        laravel::abort!(404, "Room not found or closed.");
    };

    if room.membership_for(player.id).await?.is_none() {
        if request.header("x-inertia-partial-data").is_some() {
            return Ok(redirect!(welcome::show).into_response());
        }
        if let Some(active) = room.active_match().await? {
            let was_forfeited = Seat::query()
                .filter(
                    Seat::match_id.eq(active.id)
                        & Seat::player_id.eq(player.id)
                        & Seat::status.eq(SeatStatus::Forfeited),
                )
                .exists()
                .await?;
            if was_forfeited {
                return Ok(redirect!(welcome::show).into_response());
            }
        }
    }

    let (membership, maybe_active_match) = ensure_membership(&room, player.id).await?;
    let active_match =
        wordy::advance_if_due_for_room_view(&room, maybe_active_match, &*wordlist, &*rack_generator).await?;
    let members = load_members(&room).await?;
    let messages = RoomMessage::recent_for_room(room.id, RECENT_ROOM_MESSAGES_LIMIT).await?;
    let (wordy_state, my_wordy_submission): (Option<WordyPublicState>, Option<WordyMySubmission>) =
        match active_match.as_ref() {
            Some(m) if m.game == GameKind::Wordy => {
                // Only parse structured Wordy state when it conforms; defensive for generic placeholder states.
                match wordy::extract_projections(m, player.id) {
                    Ok((pub_state, mine)) => (Some(pub_state), mine),
                    Err(_) => (None, None),
                }
            }
            _ => (None, None),
        };

    let (pusoy_dos_state, my_pusoy_dos_hand, tongits_state, my_tongits_hand, active_match_view) = match active_match {
        Some(game_match) => {
            let view = build_active_match_view(&game_match).await?;
            let my_seat = view.seats.iter().find(|s| s.player_id == player.id).map(|s| s.id);
            let (pd_pub, pd_hand) = if game_match.game == GameKind::PusoyDos {
                let pub_state: Option<PusoyDosPublicState> = serde_json::from_value(game_match.public_state()).ok();
                let priv_hand = my_seat.and_then(|seat_id| {
                    let key = seat_id.to_string();
                    let raw = game_match
                        .state
                        .get("private")
                        .and_then(|p| p.get("hands"))
                        .and_then(|h| h.get(&key))?;
                    let mut cards: Vec<Card> = serde_json::from_value(raw.clone()).ok()?;
                    sort_hand(&mut cards);
                    Some(cards)
                });
                (pub_state, priv_hand)
            } else {
                (None, None)
            };
            let (tg_pub, tg_hand) = if game_match.game == GameKind::Tongits {
                let pub_state: Option<TongitsPublicState> = serde_json::from_value(game_match.public_state()).ok();
                let priv_hand = my_seat.and_then(|seat_id| {
                    let key = seat_id.to_string();
                    let raw = game_match
                        .state
                        .get("private")
                        .and_then(|p| p.get("hands"))
                        .and_then(|h| h.get(&key))?;
                    let mut cards: Vec<Card> = serde_json::from_value(raw.clone()).ok()?;
                    sort_tongits_hand(&mut cards);
                    Some(cards)
                });
                (pub_state, priv_hand)
            } else {
                (None, None)
            };
            (pd_pub, pd_hand, tg_pub, tg_hand, Some(view))
        }
        None => (None, None, None, None, None),
    };

    let last_completed_pusoy_dos = if active_match_view.is_none() {
        load_last_completed_pusoy_dos(&room).await?
    } else {
        None
    };

    let last_completed_tongits = if active_match_view.is_none() {
        load_last_completed_tongits(&room).await?
    } else {
        None
    };

    let completed_wordy_match = if active_match_view.is_none() {
        load_latest_completed_wordy_match(&room).await?
    } else {
        None
    };

    let room_url = format!("{}/rooms/{}", request.origin(), room.code);
    let qr_svg = Room::qr_svg_for_url(&room_url)?;
    let is_host = room.host_id == player.id;
    let host_summary = PlayerSummary::from(&*room.host);
    let my_role = membership.role;
    let my_seat_id = active_match_view
        .as_ref()
        .and_then(|m| m.seats.iter().find(|s| s.player_id == player.id).map(|s| s.id));

    let view = RoomView {
        id: room.id,
        code: room.code.clone(),
        status: room.status,
        host_id: room.host_id,
        host: host_summary,
        selected_game: room.selected_game,
        selected_game_label: room.selected_game.label(),
        settings: room.settings.clone(),
        members,
        active_match: active_match_view,
        min_players: room.selected_game.min_players(),
        max_players: room.selected_game.max_players(),
    };

    Ok(inertia::render(
        "Rooms/Show",
        props! {
            room => view,
            qrSvg => qr_svg,
            roomUrl => room_url,
            isHost => is_host,
            myRole => my_role,
            mySeatId => my_seat_id,
            messages => messages,
            pusoyDosState => pusoy_dos_state,
            myPusoyDosHand => my_pusoy_dos_hand,
            lastCompletedPusoyDos => last_completed_pusoy_dos,
            tongitsState => tongits_state,
            myTongitsHand => my_tongits_hand,
            lastCompletedTongits => last_completed_tongits,
            wordyState => wordy_state,
            myWordySubmission => my_wordy_submission,
            completedWordyMatch => completed_wordy_match,
            serverNowMs => laravel::now().timestamp().as_millisecond(),
        },
    )
    .into_response())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedWordyMatchView {
    pub id: u64,
    pub state: WordyPublicState,
    pub seats: Vec<SeatView>,
}

async fn load_last_completed_pusoy_dos(room: &Room) -> laravel::Result<Option<CompletedPusoyDosView>> {
    let Some(latest) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room.id) & GameMatch::status.eq(MatchStatus::Completed))
        .order_by(GameMatch::id.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };
    if latest.game != GameKind::PusoyDos {
        return Ok(None);
    }

    let pub_state: PusoyDosPublicState = match serde_json::from_value(latest.public_state()) {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    let seats = latest.seats_in_order().await?;
    let standings = pub_state
        .standings
        .into_iter()
        .map(|entry| {
            let username = seats
                .iter()
                .find(|s| s.id == entry.seat_id)
                .map(|s| s.player.username.clone())
                .unwrap_or_else(|| format!("Seat #{}", entry.seat_id));
            CompletedStandingView {
                seat_id: entry.seat_id,
                player_id: entry.player_id,
                username,
                placement: entry.placement,
                outcome: entry.outcome,
                cards_remaining: entry.cards_remaining,
                highest_card: entry.highest_card,
            }
        })
        .collect();

    Ok(Some(CompletedPusoyDosView {
        match_id: latest.id,
        winner_player_id: latest.winner_player_id,
        standings,
        ended_at: latest.ended_at.map(|t| t.to_string()),
    }))
}

async fn load_last_completed_tongits(room: &Room) -> laravel::Result<Option<CompletedTongitsView>> {
    let Some(latest) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room.id) & GameMatch::status.eq(MatchStatus::Completed))
        .order_by(GameMatch::id.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };
    if latest.game != GameKind::Tongits {
        return Ok(None);
    }

    let pub_state: TongitsPublicState = match serde_json::from_value(latest.public_state()) {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    let seats = latest.seats_in_order().await?;
    let standings: Vec<CompletedTongitsStandingView> = pub_state
        .standings
        .into_iter()
        .map(|entry| {
            let username = seats
                .iter()
                .find(|s| s.id == entry.seat_id)
                .map(|s| s.player.username.clone())
                .unwrap_or_else(|| format!("Seat #{}", entry.seat_id));
            CompletedTongitsStandingView {
                seat_id: entry.seat_id,
                player_id: entry.player_id,
                username,
                placement: entry.placement,
                outcome: entry.outcome,
                hand_count: entry.hand_count,
                deadwood: entry.deadwood,
                is_burned: entry.is_burned,
                secret_melds: entry.secret_melds,
                deadwood_cards: entry.deadwood_cards,
                revealed: entry.revealed,
                fight_role: entry.fight_role,
            }
        })
        .collect();
    let winner_username = latest.winner_player_id.and_then(|wid| {
        seats
            .iter()
            .find(|s| s.player_id == wid)
            .map(|s| s.player.username.clone())
    });

    Ok(Some(CompletedTongitsView {
        match_id: latest.id,
        winner_player_id: latest.winner_player_id,
        winner_username,
        win_method: pub_state.win_method,
        win_reason: pub_state.win_reason,
        turn_count: pub_state.turn_count,
        jackpot_mode: pub_state.jackpot_mode,
        hand_number: pub_state.hand_number,
        streak_count: pub_state.streak_count,
        standings,
        ended_at: latest.ended_at.map(|t| t.to_string()),
    }))
}

async fn load_latest_completed_wordy_match(room: &Room) -> laravel::Result<Option<CompletedWordyMatchView>> {
    let Some(latest) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room.id) & GameMatch::status.eq(MatchStatus::Completed))
        .order_by(GameMatch::id.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };
    if latest.game != GameKind::Wordy {
        return Ok(None);
    }
    let Ok(state) = wordy::parse_state(&latest) else {
        return Ok(None);
    };
    let seats = latest
        .seats_in_order()
        .await?
        .into_iter()
        .map(|s: Seat| SeatView {
            id: s.id,
            player_id: s.player_id,
            username: s.player.username.clone(),
            seat_order: s.seat_order,
            status: s.status,
            placement: s.placement,
            outcome: s.outcome,
            is_current_turn: false,
        })
        .collect();

    Ok(Some(CompletedWordyMatchView {
        id: latest.id,
        state: state.public,
        seats,
    }))
}

pub async fn ensure_membership(room: &Room, player_id: u64) -> laravel::Result<(RoomMembership, Option<GameMatch>)> {
    if let Some(existing) = room.membership_for(player_id).await? {
        let active_match = room.active_match().await?;
        return Ok((existing, active_match));
    }

    db::transaction(async |_| {
        let active_match = room.active_match().await?;
        let role = match active_match.as_ref() {
            Some(game_match) => {
                let has_active_seat = Seat::query()
                    .filter(
                        Seat::match_id.eq(game_match.id)
                            & Seat::player_id.eq(player_id)
                            & Seat::status.eq(SeatStatus::Active),
                    )
                    .exists()
                    .await?;
                if has_active_seat {
                    RoomMembershipRole::Seated
                } else {
                    RoomMembershipRole::Spectator
                }
            }
            None => RoomMembershipRole::Seated,
        };

        let now = laravel::now().timestamp();
        let membership = create!(RoomMembership {
            room_id: room.id,
            player_id,
            role,
            joined_at: now,
        })
        .await?;

        RoomUpdated {
            code: room.code.clone(),
            reason: "member_joined".into(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>((membership, active_match))
    })
    .await
}

async fn load_members(room: &Room) -> laravel::Result<Vec<RoomMemberView>> {
    let rows = RoomMembership::query()
        .with(RoomMembership::player)
        .filter(RoomMembership::room_id.eq(room.id))
        .order_by(RoomMembership::joined_at.asc())
        .order_by(RoomMembership::id.asc())
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .map(|m| RoomMemberView {
            id: m.id,
            player_id: m.player_id,
            username: m.player.username.clone(),
            role: m.role,
            is_host: m.player_id == room.host_id,
            joined_at: m.joined_at.to_string(),
        })
        .collect())
}

async fn build_active_match_view(game_match: &GameMatch) -> laravel::Result<ActiveMatchView> {
    let seats = game_match.seats_in_order().await?;
    let seat_views = seats
        .into_iter()
        .map(|s: Seat| SeatView {
            id: s.id,
            player_id: s.player_id,
            username: s.player.username.clone(),
            seat_order: s.seat_order,
            status: s.status,
            placement: s.placement,
            outcome: s.outcome,
            is_current_turn: game_match.current_seat_id == Some(s.id),
        })
        .collect();

    Ok(ActiveMatchView {
        id: game_match.id,
        game: game_match.game,
        game_label: game_match.game.label(),
        status: game_match.status,
        current_seat_id: game_match.current_seat_id,
        winner_player_id: game_match.winner_player_id,
        started_at: game_match.started_at.to_string(),
        seats: seat_views,
        state: game_match.public_state(),
    })
}
