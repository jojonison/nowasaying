use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::stats::{self, StatsPeriod};
use crate::models::{Player, PlayerSummary};

#[laravel::query]
#[derive(Serialize)]
pub struct PlayerProfileFilters {
    #[default]
    pub period: StatsPeriod,
}

pub async fn show(player: Player, Query(filters): Query<PlayerProfileFilters>) -> laravel::Result<Page> {
    let profile = PlayerSummary::from(&player);
    let stats = stats::player_profile_stats(player.id, filters.period).await?;

    Ok(inertia::render(
        "Players/Show",
        props! {
            period => filters.period,
            profile => profile,
            overall => stats.overall,
            gameBreakdown => stats.game_breakdown,
            wordyHighlights => stats.wordy_highlights,
            pusoyDosHighlights => Option::<serde_json::Value>::None,
            tongitsHighlights => Option::<serde_json::Value>::None,
            recentMatches => stats.recent_matches,
        },
    ))
}
