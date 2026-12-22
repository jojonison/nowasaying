use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::{GameMatch, Player};

#[model(table = "tongits_hand_results")]
pub struct TongitsHandResult {
    pub id: u64,
    pub match_id: u64,
    pub player_id: u64,
    pub hand_number: i32,
    #[default]
    pub is_winner: bool,
    pub win_method: Option<String>,
    #[default]
    pub is_burned: bool,
    pub deadwood: i32,
    pub turn_count: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "match_id")]
    pub game_match: BelongsTo<GameMatch>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}

#[model(table = "tongits_melds")]
pub struct TongitsMeld {
    pub id: u64,
    pub match_id: u64,
    pub player_id: u64,
    pub hand_number: i32,
    pub kind: String,
    pub size: i32,
    pub cards: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "match_id")]
    pub game_match: BelongsTo<GameMatch>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}
