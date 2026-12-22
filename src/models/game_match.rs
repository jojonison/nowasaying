use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{GameKind, Player, Room};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SeatOutcome {
    Win,
    Loss,
    Forfeited,
    TongitsWin,
    Burned,
    Fold,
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
    pub outcome: Option<SeatOutcome>,
    pub cards_remaining: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub player: BelongsTo<Player>,
}
