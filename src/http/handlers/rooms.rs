use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::{matches, rooms};
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::http::handlers::welcome;
use crate::models::{
    GameKind, Player, PlayerSummary, RECENT_ROOM_MESSAGES_LIMIT, Room, RoomMessage, RoomSettings, RoomStatus,
};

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
    pub members: Vec<rooms::RoomMemberView>,
    pub min_players: usize,
    pub max_players: usize,
}

pub async fn store(player: Authenticated<Player>) -> laravel::Result<Redirect> {
    let room = rooms::create(player.id).await?;
    Ok(redirect!(show, room.code))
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

    let is_partial_reload = request.header("x-inertia-partial-data").is_some();
    let (membership, maybe_active_match) = match rooms::enter(&room, player.id, is_partial_reload).await? {
        rooms::EnterOutcome::RedirectHome => return Ok(redirect!(welcome::show).into_response()),
        rooms::EnterOutcome::Entered {
            membership,
            active_match,
        } => (*membership, active_match.map(|m| *m)),
    };

    let active_match_row = matches::advance_if_due(&room, maybe_active_match, &*wordlist, &*rack_generator).await?;
    let members = rooms::load_members(&room).await?;
    let messages = RoomMessage::recent_for_room(room.id, RECENT_ROOM_MESSAGES_LIMIT).await?;
    let is_host = room.host_id == player.id;

    let active_match = match active_match_row.as_ref() {
        Some(game_match) => Some(matches::project_active(game_match, player.id, is_host).await?),
        None => None,
    };

    let last_completed_match = if active_match.is_none() {
        matches::project_last_completed(&room).await?
    } else {
        None
    };

    let room_url = format!("{}/rooms/{}", request.origin(), room.code);
    let qr_svg = Room::qr_svg_for_url(&room_url)?;
    let my_seat_id = active_match
        .as_ref()
        .and_then(|m| m.seats.iter().find(|s| s.player_id == player.id).map(|s| s.id));

    let view = RoomView {
        id: room.id,
        code: room.code.clone(),
        status: room.status,
        host_id: room.host_id,
        host: PlayerSummary::from(&*room.host),
        selected_game: room.selected_game,
        selected_game_label: room.selected_game.label(),
        settings: room.settings.clone(),
        members,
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
            myRole => membership.role,
            mySeatId => my_seat_id,
            messages => messages,
            activeMatch => active_match,
            lastCompletedMatch => last_completed_match,
            serverNowMs => laravel::now().timestamp().as_millisecond(),
        },
    )
    .into_response())
}
