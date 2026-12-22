use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::events::RoomMessageSent;
use crate::models::{Player, RECENT_ROOM_MESSAGES_LIMIT, Room, RoomMessage, RoomMessageSummary};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRoomMessage {
    #[validate(required, max_length(500))]
    pub body: String,
}

pub async fn index(Params(raw_code): Params<String>, player: Authenticated<Player>) -> laravel::Result<Json<Value>> {
    let room = require_open_member_room(&raw_code, player.id).await?;
    let messages = RoomMessage::recent_for_room(room.id, RECENT_ROOM_MESSAGES_LIMIT).await?;

    Ok(Json(json!({ "messages": messages })))
}

pub async fn store(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    Valid(form): Valid<StoreRoomMessage>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let room = require_open_member_room(&raw_code, player.id).await?;
    let body = form.body.trim().to_string();
    let room_id = room.id;
    let room_code = room.code.clone();
    let player_id = player.id;
    let username = player.username.clone();

    let summary = db::transaction(async |_| {
        let message = create!(RoomMessage {
            room_id,
            player_id,
            body: &body,
        })
        .await?;

        let summary = RoomMessageSummary::from_message(&message, username);

        RoomMessageSent {
            code: room_code,
            message: summary.clone(),
        }
        .dispatch()
        .await?;

        Ok::<_, laravel::Error>(summary)
    })
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "message": summary }))))
}

async fn require_open_member_room(raw_code: &str, player_id: u64) -> laravel::Result<Room> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    if !room.is_member(player_id).await? {
        laravel::abort!(403, "Join this room to access chat.");
    }

    Ok(room)
}
