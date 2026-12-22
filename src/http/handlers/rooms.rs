use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::events::RoomUpdated;
use crate::games::wordy::{RackGenerator, Wordlist, WordyMySubmission, WordyPublicState};
use crate::http::handlers::wordy;
use crate::models::{
    GameKind, GameMatch, MatchStatus, Player, PlayerSummary, Room, RoomMembership, RoomMembershipRole, RoomSettings,
    RoomStatus, Seat, SeatStatus,
};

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
        .with((Room::host, Room::memberships))
        .filter(Room::status.eq(RoomStatus::Open))
        .order_by(Room::updated_at.desc())
        .get()
        .await?;

    let mut entries = Vec::with_capacity(rooms.len());
    for room in rooms {
        let host_username = room.host.username.clone();
        let player_count = room.memberships.len();
        let active_match = room.active_match().await?;
        entries.push(RoomDirectoryEntry {
            id: room.id,
            code: room.code,
            host_username,
            player_count,
            selected_game: room.selected_game,
            selected_game_label: room.selected_game.label(),
            has_active_match: active_match.is_some(),
            active_match_game: active_match.as_ref().map(|m| m.game),
            active_match_game_label: active_match.as_ref().map(|m| m.game.label()),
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
) -> laravel::Result<Page> {
    let code = Room::normalize_code(&raw_code);
    let Some(room) = Room::query()
        .with(Room::host)
        .filter(Room::code.eq(&code) & Room::status.eq(RoomStatus::Open))
        .first()
        .await?
    else {
        laravel::abort!(404, "Room not found or closed.");
    };

    let (membership, maybe_active_match) = ensure_membership(&room, player.id).await?;
    let active_match =
        wordy::advance_if_due_for_room_view(&room, maybe_active_match, &*wordlist, &*rack_generator).await?;
    let members = load_members(&room).await?;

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

    let completed_wordy_match = if active_match.is_none() {
        load_latest_completed_wordy_match(&room).await?
    } else {
        None
    };

    let active_match_view = match active_match {
        Some(game_match) => Some(build_active_match_view(&game_match).await?),
        None => None,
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
            wordyState => wordy_state,
            myWordySubmission => my_wordy_submission,
            completedWordyMatch => completed_wordy_match,
        },
    ))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedWordyMatchView {
    pub id: u64,
    pub state: WordyPublicState,
    pub seats: Vec<SeatView>,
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
        let role = if active_match.is_some() {
            RoomMembershipRole::Spectator
        } else {
            RoomMembershipRole::Seated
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
