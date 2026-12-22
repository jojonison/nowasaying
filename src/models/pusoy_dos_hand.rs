use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::{GameMatch, Player};

#[model(table = "pusoy_dos_hands")]
pub struct PusoyDosHand {
    pub id: u64,
    pub match_id: u64,
    pub player_id: u64,
    pub category: String,
    pub rank_score: i64,
    pub cards: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "match_id")]
    pub game_match: BelongsTo<GameMatch>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}
