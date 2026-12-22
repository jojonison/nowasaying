use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::rooms;
use crate::events::RoomMessageSent;
use crate::models::{Player, RECENT_ROOM_MESSAGES_LIMIT, RoomMessage, RoomMessageSummary};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRoomMessage {
    #[validate(required, max_length(500))]
    pub body: String,
}

pub async fn index(Params(raw_code): Params<String>, player: Authenticated<Player>) -> laravel::Result<Json<Value>> {
    let (room, _) = rooms::require_open_member_room(&raw_code, player.id, "Join this room to access chat.").await?;
    let messages = RoomMessage::recent_for_room(room.id, RECENT_ROOM_MESSAGES_LIMIT).await?;

    Ok(Json(json!({ "messages": messages })))
}

pub async fn store(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    Valid(form): Valid<StoreRoomMessage>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (room, _) = rooms::require_open_member_room(&raw_code, player.id, "Join this room to access chat.").await?;
    let body = form.body.trim().to_string();
    let room_id = room.id;
    let room_code = room.code.clone();
    let player_id = player.id;
    let username = player.username.clone();

    let (summary, event) = db::transaction(async |_| {
        let message = create!(RoomMessage {
            room_id,
            player_id,
            body: &body,
        })
        .await?;

        let summary = RoomMessageSummary::from_message(&message, username);
        let event = RoomMessageSent {
            code: room_code,
            message: summary.clone(),
        };

        Ok::<_, laravel::Error>((summary, event))
    })
    .await?;

    event.dispatch().await?;

    Ok((StatusCode::CREATED, Json(json!({ "message": summary }))))
}
