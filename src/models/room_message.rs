use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Player, Room};

pub const MAX_ROOM_MESSAGE_LEN: usize = 500;
pub const RECENT_ROOM_MESSAGES_LIMIT: usize = 100;

#[model(table = "room_messages")]
pub struct RoomMessage {
    pub id: u64,
    pub room_id: u64,
    pub player_id: u64,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub room: BelongsTo<Room>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMessageSummary {
    pub id: u64,
    pub player_id: u64,
    pub username: String,
    pub body: String,
    pub created_at: String,
}

impl RoomMessageSummary {
    pub fn from_message(message: &RoomMessage, username: String) -> Self {
        Self {
            id: message.id,
            player_id: message.player_id,
            username,
            body: message.body.clone(),
            created_at: message.created_at.to_string(),
        }
    }
}

impl RoomMessage {
    pub async fn recent_for_room(room_id: u64, limit: usize) -> laravel::Result<Vec<RoomMessageSummary>> {
        let mut rows = RoomMessage::query()
            .with(RoomMessage::player)
            .filter(RoomMessage::room_id.eq(room_id))
            .order_by(RoomMessage::id.desc())
            .limit(limit as u64)
            .get()
            .await?;

        rows.reverse();

        Ok(rows
            .into_iter()
            .map(|msg| {
                let username = msg.player.username.clone();
                RoomMessageSummary::from_message(&msg, username)
            })
            .collect())
    }
}
