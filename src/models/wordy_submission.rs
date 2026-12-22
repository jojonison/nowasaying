use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{GameMatch, Player};

#[model(table = "wordy_submissions")]
pub struct WordySubmission {
    pub id: u64,
    pub match_id: u64,
    pub player_id: u64,
    pub round_number: i32,
    pub word: String,
    pub length: i32,
    #[default]
    pub is_valid: bool,
    #[default]
    pub is_winner: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "match_id")]
    pub game_match: BelongsTo<GameMatch>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}
