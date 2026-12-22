use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{GameKind, Player, Room};

const PRIVATE_STATE_KEYS: &[&str] = &["private", "hands", "submissions", "secret_melds", "stock_order"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    Active,
    Completed,
    Aborted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SeatStatus {
    Active,
    Forfeited,
}

#[model(table = "matches")]
pub struct GameMatch {
    pub id: u64,
    pub room_id: u64,
    pub game: GameKind,
    #[default]
    pub status: MatchStatus,
    pub state: Value,
    pub current_seat_id: Option<u64>,
    pub winner_player_id: Option<u64>,
    #[default]
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub room: BelongsTo<Room>,
}

impl GameMatch {
    /// Returns the public subset of Match state safe to expose to Spectators and Room broadcasts.
    ///
    /// Games that store `{ "public": ..., "private": ... }` have only `"public"` returned;
    /// otherwise known private top-level keys are stripped defensively.
    pub fn public_state(&self) -> Value {
        if let Some(public) = self.state.get("public") {
            return public.clone();
        }
        let Some(obj) = self.state.as_object() else {
            return self.state.clone();
        };
        let filtered = obj
            .iter()
            .filter(|(k, _)| !PRIVATE_STATE_KEYS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Value::Object(filtered)
    }

    pub async fn seats_in_order(&self) -> laravel::Result<Vec<Seat>> {
        Seat::query()
            .with(Seat::player)
            .filter(Seat::match_id.eq(self.id))
            .order_by(Seat::seat_order.asc())
            .get()
            .await
    }
}

#[model(table = "seats")]
pub struct Seat {
    pub id: u64,
    pub match_id: u64,
    pub player_id: u64,
    pub seat_order: i32,
    #[default]
    pub status: SeatStatus,
    pub placement: Option<i32>,
    pub outcome: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub player: BelongsTo<Player>,
}
