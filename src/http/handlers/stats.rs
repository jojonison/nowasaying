use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::stats::{self, StatsPeriod, StatsTab};

#[laravel::query]
#[derive(Serialize)]
pub struct StatsFilters {
    #[default]
    pub period: StatsPeriod,
    #[default]
    pub tab: StatsTab,
}

pub async fn index(Query(filters): Query<StatsFilters>) -> laravel::Result<Page> {
    let overall = match filters.tab {
        StatsTab::Overall => Some(stats::overall_stats(filters.period).await?),
        _ => None,
    };
    let wordy = match filters.tab {
        StatsTab::Wordy => Some(stats::wordy_stats(filters.period).await?),
        _ => None,
    };

    Ok(inertia::render(
        "Stats/Index",
        props! {
            period => filters.period,
            tab => filters.tab,
            overall => overall,
            wordy => wordy,
            pusoyDos => Option::<serde_json::Value>::None,
            tongits => Option::<serde_json::Value>::None,
        },
    ))
}
