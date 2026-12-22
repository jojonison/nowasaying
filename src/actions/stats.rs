use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::GameKind;

const RECENT_MATCHES_LIMIT: i64 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatsPeriod {
    #[default]
    All,
    Today,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatsTab {
    #[default]
    Overall,
    Wordy,
    PusoyDos,
    Tongits,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchPlayerSummary {
    pub player_id: u64,
    pub username: String,
    pub placement: Option<i32>,
    pub outcome: Option<String>,
    pub is_winner: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentMatchView {
    pub id: u64,
    pub game: GameKind,
    pub game_label: &'static str,
    pub room_code: String,
    pub winner_id: Option<u64>,
    pub winner_username: Option<String>,
    pub player_count: usize,
    pub ended_at: String,
    pub players: Vec<MatchPlayerSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverallSummary {
    pub total_matches: u64,
    pub active_players: u64,
    pub wordy_matches: u64,
    pub pusoy_dos_matches: u64,
    pub tongits_matches: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverallLeaderboardRow {
    pub rank: usize,
    pub player_id: u64,
    pub username: String,
    pub matches_played: u64,
    pub wins: u64,
    pub win_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverallStatsView {
    pub summary: OverallSummary,
    pub leaderboard: Vec<OverallLeaderboardRow>,
    pub recent_matches: Vec<RecentMatchView>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordySummary {
    pub total_matches: u64,
    pub total_submissions: u64,
    pub total_valid_submissions: u64,
    pub avg_valid_word_length: f64,
    pub valid_accuracy_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyLeaderboardRow {
    pub rank: usize,
    pub player_id: u64,
    pub username: String,
    pub match_wins: u64,
    pub matches_played: u64,
    pub round_wins: u64,
    pub valid_submissions: u64,
    pub total_submissions: u64,
    pub avg_valid_word_length: f64,
    pub valid_accuracy_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyLongestWordRow {
    pub rank: usize,
    pub word: String,
    pub length: u32,
    pub player_id: u64,
    pub username: String,
    pub achieved_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyStatsView {
    pub summary: WordySummary,
    pub leaderboard: Vec<WordyLeaderboardRow>,
    pub top_longest_words: Vec<WordyLongestWordRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerOverallRecord {
    pub matches_played: u64,
    pub wins: u64,
    pub losses: u64,
    pub win_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerGameBreakdown {
    pub game: GameKind,
    pub game_label: &'static str,
    pub matches_played: u64,
    pub wins: u64,
    pub win_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerWordyHighlights {
    pub matches_played: u64,
    pub match_wins: u64,
    pub round_wins: u64,
    pub longest_valid_word: Option<String>,
    pub longest_valid_word_length: Option<u32>,
    pub avg_valid_word_length: f64,
    pub valid_submissions: u64,
    pub total_submissions: u64,
    pub valid_accuracy_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PusoyDosSummary {
    pub total_matches: u64,
    pub total_five_card_hands: u64,
    pub avg_cards_remaining_on_loss: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PusoyDosLeaderboardRow {
    pub rank: usize,
    pub player_id: u64,
    pub username: String,
    pub matches_played: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub avg_cards_remaining_on_loss: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PusoyDosBestHandRow {
    pub id: u64,
    pub rank: usize,
    pub category: String,
    pub category_label: &'static str,
    pub rank_score: i64,
    pub cards: serde_json::Value,
    pub player_id: u64,
    pub username: String,
    pub achieved_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PusoyDosStatsView {
    pub summary: PusoyDosSummary,
    pub leaderboard: Vec<PusoyDosLeaderboardRow>,
    pub top_best_hands: Vec<PusoyDosBestHandRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerPusoyDosHighlights {
    pub matches_played: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub avg_cards_remaining_on_loss: f64,
    pub best_hand: Option<PusoyDosBestHandRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsSummary {
    pub total_matches: u64,
    pub total_tongits_wins: u64,
    pub total_fight_wins: u64,
    pub total_burns: u64,
    pub fastest_tongits_turns: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsLeaderboardRow {
    pub rank: usize,
    pub player_id: u64,
    pub username: String,
    pub matches_played: u64,
    pub match_wins: u64,
    pub win_rate: f64,
    pub tongits_wins: u64,
    pub fight_wins: u64,
    pub stock_out_wins: u64,
    pub times_burned: u64,
    pub longest_win_streak: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsFastestWinRow {
    pub rank: usize,
    pub match_id: u64,
    pub turn_count: i32,
    pub player_id: u64,
    pub username: String,
    pub achieved_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsBestMeldRow {
    pub id: u64,
    pub rank: usize,
    pub kind: String,
    pub size: i32,
    pub cards: serde_json::Value,
    pub player_id: u64,
    pub username: String,
    pub achieved_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsStatsView {
    pub summary: TongitsSummary,
    pub leaderboard: Vec<TongitsLeaderboardRow>,
    pub fastest_tongits: Vec<TongitsFastestWinRow>,
    pub best_sets: Vec<TongitsBestMeldRow>,
    pub longest_runs: Vec<TongitsBestMeldRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTongitsHighlights {
    pub matches_played: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub tongits_wins: u64,
    pub fight_wins: u64,
    pub times_burned: u64,
    pub longest_win_streak: u64,
    pub fastest_tongits_turns: Option<i32>,
    pub best_meld: Option<TongitsBestMeldRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfileStats {
    pub overall: PlayerOverallRecord,
    pub game_breakdown: Vec<PlayerGameBreakdown>,
    pub wordy_highlights: PlayerWordyHighlights,
    pub pusoy_dos_highlights: PlayerPusoyDosHighlights,
    pub tongits_highlights: PlayerTongitsHighlights,
    pub recent_matches: Vec<RecentMatchView>,
}

pub fn period_window(period: StatsPeriod) -> laravel::Result<(bool, Timestamp, Timestamp)> {
    let now = laravel::now();
    match period {
        StatsPeriod::All => {
            let dummy = now.timestamp();
            Ok((true, dummy, dummy))
        }
        StatsPeriod::Today => {
            let start = now.start_of_day()?.timestamp();
            let end = now.plus(1.day()).start_of_day()?.timestamp();
            Ok((false, start, end))
        }
    }
}

pub fn round_1dp(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

pub fn pct(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        round_1dp(numerator as f64 * 100.0 / denominator as f64)
    }
}

pub async fn overall_stats(period: StatsPeriod) -> laravel::Result<OverallStatsView> {
    let (is_all, start, end) = period_window(period)?;

    let summary_row: OverallSummaryRow = db::query!(
        "SELECT
            COUNT(DISTINCT m.id)::bigint AS total_matches,
            COUNT(DISTINCT s.player_id)::bigint AS active_players,
            COUNT(DISTINCT CASE WHEN m.game = 'wordy' THEN m.id END)::bigint AS wordy_matches,
            COUNT(DISTINCT CASE WHEN m.game = 'pusoy_dos' THEN m.id END)::bigint AS pusoy_dos_matches,
            COUNT(DISTINCT CASE WHEN m.game = 'tongits' THEN m.id END)::bigint AS tongits_matches
        FROM matches m
        LEFT JOIN seats s ON s.match_id = m.id
        WHERE m.status = 'completed'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .select_one_as()
    .await?
    .unwrap_or(OverallSummaryRow {
        total_matches: 0,
        active_players: 0,
        wordy_matches: 0,
        pusoy_dos_matches: 0,
        tongits_matches: 0,
    });

    let leaderboard_rows: Vec<OverallLeaderboardDbRow> = db::query!(
        "SELECT
            p.id AS player_id,
            p.username,
            COUNT(DISTINCT m.id)::bigint AS matches_played,
            COUNT(DISTINCT CASE WHEN m.winner_player_id = p.id THEN m.id END)::bigint AS wins
        FROM seats s
        INNER JOIN matches m ON m.id = s.match_id
        INNER JOIN players p ON p.id = s.player_id
        WHERE m.status = 'completed'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        GROUP BY p.id, p.username
        ORDER BY
            wins DESC,
            CASE
                WHEN COUNT(DISTINCT m.id) > 0
                THEN COUNT(DISTINCT CASE WHEN m.winner_player_id = p.id THEN m.id END)::double precision
                     / COUNT(DISTINCT m.id)::double precision
                ELSE 0
            END DESC,
            matches_played DESC,
            p.username ASC"
    )
    .select_as()
    .await?;

    let leaderboard = leaderboard_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let matches_played = row.matches_played.max(0) as u64;
            let wins = row.wins.max(0) as u64;
            OverallLeaderboardRow {
                rank: idx + 1,
                player_id: row.player_id as u64,
                username: row.username,
                matches_played,
                wins,
                win_rate: pct(wins, matches_played),
            }
        })
        .collect();

    let recent_matches = recent_completed_matches(period, None).await?;

    Ok(OverallStatsView {
        summary: OverallSummary {
            total_matches: summary_row.total_matches.max(0) as u64,
            active_players: summary_row.active_players.max(0) as u64,
            wordy_matches: summary_row.wordy_matches.max(0) as u64,
            pusoy_dos_matches: summary_row.pusoy_dos_matches.max(0) as u64,
            tongits_matches: summary_row.tongits_matches.max(0) as u64,
        },
        leaderboard,
        recent_matches,
    })
}

pub async fn wordy_stats(period: StatsPeriod) -> laravel::Result<WordyStatsView> {
    let (is_all, start, end) = period_window(period)?;

    let total_matches = db::query!(
        "SELECT COUNT(*)::bigint
        FROM matches m
        WHERE m.status = 'completed'
          AND m.game = 'wordy'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;

    let sub_summary: WordySummaryDbRow = db::query!(
        "SELECT
            COUNT(ws.id)::bigint AS total_submissions,
            COUNT(CASE WHEN ws.is_valid THEN 1 END)::bigint AS total_valid_submissions,
            COALESCE(AVG(ws.length) FILTER (WHERE ws.is_valid), 0)::double precision AS avg_valid_word_length
        FROM wordy_submissions ws
        INNER JOIN matches m ON m.id = ws.match_id
        WHERE m.status = 'completed'
          AND m.game = 'wordy'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .select_one_as()
    .await?
    .unwrap_or(WordySummaryDbRow {
        total_submissions: 0,
        total_valid_submissions: 0,
        avg_valid_word_length: 0.0,
    });

    let total_submissions = sub_summary.total_submissions.max(0) as u64;
    let total_valid_submissions = sub_summary.total_valid_submissions.max(0) as u64;

    let leaderboard_rows: Vec<WordyLeaderboardDbRow> = db::query!(
        "WITH player_matches AS (
            SELECT
                p.id AS player_id,
                p.username,
                COUNT(DISTINCT m.id)::bigint AS matches_played,
                COUNT(DISTINCT CASE WHEN m.winner_player_id = p.id THEN m.id END)::bigint AS match_wins
            FROM seats s
            INNER JOIN matches m ON m.id = s.match_id
            INNER JOIN players p ON p.id = s.player_id
            WHERE m.status = 'completed'
              AND m.game = 'wordy'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY p.id, p.username
        ),
        player_subs AS (
            SELECT
                ws.player_id,
                COUNT(CASE WHEN ws.is_winner THEN 1 END)::bigint AS round_wins,
                COUNT(CASE WHEN ws.is_valid THEN 1 END)::bigint AS valid_submissions,
                COUNT(ws.id)::bigint AS total_submissions,
                COALESCE(AVG(ws.length) FILTER (WHERE ws.is_valid), 0)::double precision AS avg_valid_word_length
            FROM wordy_submissions ws
            INNER JOIN matches m ON m.id = ws.match_id
            WHERE m.status = 'completed'
              AND m.game = 'wordy'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY ws.player_id
        )
        SELECT
            pm.player_id,
            pm.username,
            pm.matches_played,
            pm.match_wins,
            COALESCE(ps.round_wins, 0)::bigint AS round_wins,
            COALESCE(ps.valid_submissions, 0)::bigint AS valid_submissions,
            COALESCE(ps.total_submissions, 0)::bigint AS total_submissions,
            COALESCE(ps.avg_valid_word_length, 0)::double precision AS avg_valid_word_length
        FROM player_matches pm
        LEFT JOIN player_subs ps ON ps.player_id = pm.player_id
        ORDER BY
            pm.match_wins DESC,
            COALESCE(ps.round_wins, 0) DESC,
            COALESCE(ps.avg_valid_word_length, 0) DESC,
            pm.username ASC"
    )
    .select_as()
    .await?;

    let leaderboard = leaderboard_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let valid_submissions = row.valid_submissions.max(0) as u64;
            let total_submissions = row.total_submissions.max(0) as u64;
            WordyLeaderboardRow {
                rank: idx + 1,
                player_id: row.player_id as u64,
                username: row.username,
                match_wins: row.match_wins.max(0) as u64,
                matches_played: row.matches_played.max(0) as u64,
                round_wins: row.round_wins.max(0) as u64,
                valid_submissions,
                total_submissions,
                avg_valid_word_length: round_1dp(row.avg_valid_word_length),
                valid_accuracy_pct: pct(valid_submissions, total_submissions),
            }
        })
        .collect();

    let longest_rows: Vec<WordyLongestWordDbRow> = db::query!(
        "WITH deduped AS (
            SELECT DISTINCT ON (ws.player_id, LOWER(ws.word))
                ws.id,
                LOWER(ws.word) AS word,
                ws.length,
                ws.player_id,
                p.username,
                COALESCE(ws.created_at, m.ended_at) AS achieved_at
            FROM wordy_submissions ws
            INNER JOIN matches m ON m.id = ws.match_id
            INNER JOIN players p ON p.id = ws.player_id
            WHERE m.status = 'completed'
              AND m.game = 'wordy'
              AND ws.is_valid = true
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            ORDER BY ws.player_id, LOWER(ws.word), COALESCE(ws.created_at, m.ended_at) ASC, ws.id ASC
        )
        SELECT word, length, player_id, username, achieved_at
        FROM deduped
        ORDER BY length DESC, achieved_at ASC, word ASC, id ASC
        LIMIT 5"
    )
    .select_as()
    .await?;

    let top_longest_words = longest_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| WordyLongestWordRow {
            rank: idx + 1,
            word: row.word,
            length: row.length.max(0) as u32,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        })
        .collect();

    Ok(WordyStatsView {
        summary: WordySummary {
            total_matches,
            total_submissions,
            total_valid_submissions,
            avg_valid_word_length: round_1dp(sub_summary.avg_valid_word_length),
            valid_accuracy_pct: pct(total_valid_submissions, total_submissions),
        },
        leaderboard,
        top_longest_words,
    })
}

pub async fn pusoy_dos_stats(period: StatsPeriod) -> laravel::Result<PusoyDosStatsView> {
    let (is_all, start, end) = period_window(period)?;

    let summary_row: PusoyDosSummaryDbRow = db::query!(
        "WITH completed_matches AS (
            SELECT m.id, m.state
            FROM matches m
            WHERE m.status = 'completed'
              AND m.game = 'pusoy_dos'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ),
        loss_standings AS (
            SELECT (entry->>'cards_remaining')::integer AS cards_remaining
            FROM completed_matches cm
            CROSS JOIN LATERAL jsonb_array_elements(
                CASE
                    WHEN jsonb_typeof(cm.state->'public'->'standings') = 'array'
                    THEN cm.state->'public'->'standings'
                    ELSE '[]'::jsonb
                END
            ) AS entry
            WHERE entry->>'outcome' = 'loss'
              AND jsonb_typeof(entry->'cards_remaining') = 'number'
        )
        SELECT
            (SELECT COUNT(*)::bigint FROM completed_matches) AS total_matches,
            (SELECT COUNT(*)::bigint
             FROM pusoy_dos_hands h
             INNER JOIN completed_matches cm ON cm.id = h.match_id) AS total_five_card_hands,
            (SELECT COALESCE(AVG(cards_remaining), 0)::double precision FROM loss_standings) AS avg_cards_remaining_on_loss"
    )
    .select_one_as()
    .await?
    .unwrap_or(PusoyDosSummaryDbRow {
        total_matches: 0,
        total_five_card_hands: 0,
        avg_cards_remaining_on_loss: 0.0,
    });

    let leaderboard_rows: Vec<PusoyDosLeaderboardDbRow> = db::query!(
        "WITH player_matches AS (
            SELECT
                p.id AS player_id,
                p.username,
                COUNT(DISTINCT m.id)::bigint AS matches_played,
                COUNT(DISTINCT CASE WHEN m.winner_player_id = p.id THEN m.id END)::bigint AS wins
            FROM seats s
            INNER JOIN matches m ON m.id = s.match_id
            INNER JOIN players p ON p.id = s.player_id
            WHERE m.status = 'completed'
              AND m.game = 'pusoy_dos'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY p.id, p.username
        ),
        player_losses AS (
            SELECT
                (entry->>'player_id')::bigint AS player_id,
                AVG((entry->>'cards_remaining')::integer)::double precision AS avg_cards_remaining_on_loss
            FROM matches m
            CROSS JOIN LATERAL jsonb_array_elements(
                CASE
                    WHEN jsonb_typeof(m.state->'public'->'standings') = 'array'
                    THEN m.state->'public'->'standings'
                    ELSE '[]'::jsonb
                END
            ) AS entry
            WHERE m.status = 'completed'
              AND m.game = 'pusoy_dos'
              AND entry->>'outcome' = 'loss'
              AND jsonb_typeof(entry->'cards_remaining') = 'number'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY (entry->>'player_id')::bigint
        )
        SELECT
            pm.player_id,
            pm.username,
            pm.matches_played,
            pm.wins,
            COALESCE(pl.avg_cards_remaining_on_loss, 0)::double precision AS avg_cards_remaining_on_loss
        FROM player_matches pm
        LEFT JOIN player_losses pl ON pl.player_id = pm.player_id
        ORDER BY
            pm.wins DESC,
            CASE
                WHEN pm.matches_played > 0
                THEN pm.wins::double precision / pm.matches_played::double precision
                ELSE 0
            END DESC,
            COALESCE(pl.avg_cards_remaining_on_loss, 999) ASC,
            pm.username ASC"
    )
    .select_as()
    .await?;

    let leaderboard = leaderboard_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let matches_played = row.matches_played.max(0) as u64;
            let wins = row.wins.max(0) as u64;
            PusoyDosLeaderboardRow {
                rank: idx + 1,
                player_id: row.player_id as u64,
                username: row.username,
                matches_played,
                wins,
                win_rate: pct(wins, matches_played),
                avg_cards_remaining_on_loss: round_1dp(row.avg_cards_remaining_on_loss),
            }
        })
        .collect();

    let best_hand_rows: Vec<PusoyDosBestHandDbRow> = db::query!(
        "SELECT
            h.id,
            h.category,
            h.rank_score,
            h.cards,
            h.player_id,
            p.username,
            COALESCE(h.created_at, m.ended_at) AS achieved_at
        FROM pusoy_dos_hands h
        INNER JOIN matches m ON m.id = h.match_id
        INNER JOIN players p ON p.id = h.player_id
        WHERE m.status = 'completed'
          AND m.game = 'pusoy_dos'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY h.rank_score DESC, COALESCE(h.created_at, m.ended_at) ASC, h.id ASC
        LIMIT 5"
    )
    .select_as()
    .await?;

    let top_best_hands = best_hand_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| PusoyDosBestHandRow {
            id: row.id as u64,
            rank: idx + 1,
            category_label: pusoy_dos_category_label(&row.category),
            category: row.category,
            rank_score: row.rank_score,
            cards: row.cards,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        })
        .collect();

    Ok(PusoyDosStatsView {
        summary: PusoyDosSummary {
            total_matches: summary_row.total_matches.max(0) as u64,
            total_five_card_hands: summary_row.total_five_card_hands.max(0) as u64,
            avg_cards_remaining_on_loss: round_1dp(summary_row.avg_cards_remaining_on_loss),
        },
        leaderboard,
        top_best_hands,
    })
}

pub async fn tongits_stats(period: StatsPeriod) -> laravel::Result<TongitsStatsView> {
    let (is_all, start, end) = period_window(period)?;

    let summary_row: TongitsSummaryDbRow = db::query!(
        "WITH completed_matches AS (
            SELECT m.id
            FROM matches m
            WHERE m.status = 'completed'
              AND m.game = 'tongits'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        )
        SELECT
            (SELECT COUNT(*)::bigint FROM completed_matches) AS total_matches,
            (SELECT COUNT(*)::bigint
             FROM tongits_hand_results hr
             INNER JOIN completed_matches cm ON cm.id = hr.match_id
             WHERE hr.is_winner = true AND hr.win_method = 'tongits') AS total_tongits_wins,
            (SELECT COUNT(*)::bigint
             FROM tongits_hand_results hr
             INNER JOIN completed_matches cm ON cm.id = hr.match_id
             WHERE hr.is_winner = true AND hr.win_method = 'fight') AS total_fight_wins,
            (SELECT COUNT(*)::bigint
             FROM tongits_hand_results hr
             INNER JOIN completed_matches cm ON cm.id = hr.match_id
             WHERE hr.is_burned = true) AS total_burns,
            (SELECT MIN(hr.turn_count)::integer
             FROM tongits_hand_results hr
             INNER JOIN completed_matches cm ON cm.id = hr.match_id
             WHERE hr.is_winner = true AND hr.win_method = 'tongits') AS fastest_tongits_turns"
    )
    .select_one_as()
    .await?
    .unwrap_or(TongitsSummaryDbRow {
        total_matches: 0,
        total_tongits_wins: 0,
        total_fight_wins: 0,
        total_burns: 0,
        fastest_tongits_turns: None,
    });

    let leaderboard_rows: Vec<TongitsLeaderboardDbRow> = db::query!(
        "WITH player_matches AS (
            SELECT
                p.id AS player_id,
                p.username,
                COUNT(DISTINCT m.id)::bigint AS matches_played,
                COUNT(DISTINCT CASE WHEN m.winner_player_id = p.id THEN m.id END)::bigint AS match_wins
            FROM seats s
            INNER JOIN matches m ON m.id = s.match_id
            INNER JOIN players p ON p.id = s.player_id
            WHERE m.status = 'completed'
              AND m.game = 'tongits'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY p.id, p.username
        ),
        player_hands AS (
            SELECT
                hr.player_id,
                COUNT(CASE WHEN hr.is_winner = true AND hr.win_method = 'tongits' THEN 1 END)::bigint AS tongits_wins,
                COUNT(CASE WHEN hr.is_winner = true AND hr.win_method = 'fight' THEN 1 END)::bigint AS fight_wins,
                COUNT(CASE WHEN hr.is_winner = true AND hr.win_method = 'stock_out' THEN 1 END)::bigint AS stock_out_wins,
                COUNT(CASE WHEN hr.is_burned = true THEN 1 END)::bigint AS times_burned
            FROM tongits_hand_results hr
            INNER JOIN matches m ON m.id = hr.match_id
            WHERE m.status = 'completed'
              AND m.game = 'tongits'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
            GROUP BY hr.player_id
        )
        SELECT
            pm.player_id,
            pm.username,
            pm.matches_played,
            pm.match_wins,
            COALESCE(ph.tongits_wins, 0)::bigint AS tongits_wins,
            COALESCE(ph.fight_wins, 0)::bigint AS fight_wins,
            COALESCE(ph.stock_out_wins, 0)::bigint AS stock_out_wins,
            COALESCE(ph.times_burned, 0)::bigint AS times_burned
        FROM player_matches pm
        LEFT JOIN player_hands ph ON ph.player_id = pm.player_id"
    )
    .select_as()
    .await?;

    let streaks = tongits_longest_win_streaks(period, None).await?;

    let mut leaderboard: Vec<TongitsLeaderboardRow> = leaderboard_rows
        .into_iter()
        .map(|row| {
            let matches_played = row.matches_played.max(0) as u64;
            let match_wins = row.match_wins.max(0) as u64;
            let longest_win_streak = streaks.get(&row.player_id).copied().unwrap_or(0);
            TongitsLeaderboardRow {
                rank: 0,
                player_id: row.player_id as u64,
                username: row.username,
                matches_played,
                match_wins,
                win_rate: pct(match_wins, matches_played),
                tongits_wins: row.tongits_wins.max(0) as u64,
                fight_wins: row.fight_wins.max(0) as u64,
                stock_out_wins: row.stock_out_wins.max(0) as u64,
                times_burned: row.times_burned.max(0) as u64,
                longest_win_streak,
            }
        })
        .collect();

    leaderboard.sort_by(|a, b| {
        b.match_wins
            .cmp(&a.match_wins)
            .then_with(|| b.tongits_wins.cmp(&a.tongits_wins))
            .then_with(|| b.fight_wins.cmp(&a.fight_wins))
            .then_with(|| b.longest_win_streak.cmp(&a.longest_win_streak))
            .then_with(|| a.username.cmp(&b.username))
    });
    for (idx, row) in leaderboard.iter_mut().enumerate() {
        row.rank = idx + 1;
    }

    let fastest_rows: Vec<TongitsFastestWinDbRow> = db::query!(
        "SELECT
            hr.match_id,
            hr.turn_count,
            hr.player_id,
            p.username,
            COALESCE(hr.created_at, m.ended_at) AS achieved_at
        FROM tongits_hand_results hr
        INNER JOIN matches m ON m.id = hr.match_id
        INNER JOIN players p ON p.id = hr.player_id
        WHERE m.status = 'completed'
          AND m.game = 'tongits'
          AND hr.is_winner = true
          AND hr.win_method = 'tongits'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY hr.turn_count ASC, COALESCE(hr.created_at, m.ended_at) ASC, hr.id ASC
        LIMIT 5"
    )
    .select_as()
    .await?;

    let fastest_tongits = fastest_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| TongitsFastestWinRow {
            rank: idx + 1,
            match_id: row.match_id as u64,
            turn_count: row.turn_count,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        })
        .collect();

    let best_set_rows: Vec<TongitsBestMeldDbRow> = db::query!(
        "SELECT
            tm.id,
            tm.kind,
            tm.size,
            tm.cards,
            tm.player_id,
            p.username,
            COALESCE(tm.created_at, m.ended_at) AS achieved_at
        FROM tongits_melds tm
        INNER JOIN matches m ON m.id = tm.match_id
        INNER JOIN players p ON p.id = tm.player_id
        WHERE m.status = 'completed'
          AND m.game = 'tongits'
          AND tm.kind = 'set'
          AND tm.size = 4
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY COALESCE(tm.created_at, m.ended_at) ASC, tm.id ASC
        LIMIT 5"
    )
    .select_as()
    .await?;

    let longest_run_rows: Vec<TongitsBestMeldDbRow> = db::query!(
        "SELECT
            tm.id,
            tm.kind,
            tm.size,
            tm.cards,
            tm.player_id,
            p.username,
            COALESCE(tm.created_at, m.ended_at) AS achieved_at
        FROM tongits_melds tm
        INNER JOIN matches m ON m.id = tm.match_id
        INNER JOIN players p ON p.id = tm.player_id
        WHERE m.status = 'completed'
          AND m.game = 'tongits'
          AND tm.kind = 'run'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY tm.size DESC, COALESCE(tm.created_at, m.ended_at) ASC, tm.id ASC
        LIMIT 5"
    )
    .select_as()
    .await?;

    Ok(TongitsStatsView {
        summary: TongitsSummary {
            total_matches: summary_row.total_matches.max(0) as u64,
            total_tongits_wins: summary_row.total_tongits_wins.max(0) as u64,
            total_fight_wins: summary_row.total_fight_wins.max(0) as u64,
            total_burns: summary_row.total_burns.max(0) as u64,
            fastest_tongits_turns: summary_row.fastest_tongits_turns,
        },
        leaderboard,
        fastest_tongits,
        best_sets: map_best_meld_rows(best_set_rows),
        longest_runs: map_best_meld_rows(longest_run_rows),
    })
}

pub async fn player_profile_stats(player_id: u64, period: StatsPeriod) -> laravel::Result<PlayerProfileStats> {
    let (is_all, start, end) = period_window(period)?;
    let pid = player_id as i64;

    #[derive(Debug, db::FromRow)]
    struct GameBreakdownDbRow {
        game: String,
        matches_played: i64,
        wins: i64,
    }

    let breakdown_rows: Vec<GameBreakdownDbRow> = db::query!(
        "SELECT
            m.game,
            COUNT(DISTINCT m.id)::bigint AS matches_played,
            COUNT(DISTINCT CASE WHEN m.winner_player_id = {pid} THEN m.id END)::bigint AS wins
        FROM seats s
        INNER JOIN matches m ON m.id = s.match_id
        WHERE s.player_id = {pid}
          AND m.status = 'completed'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        GROUP BY m.game"
    )
    .select_as()
    .await?;

    let mut wordy_counts = (0u64, 0u64);
    let mut pusoy_dos_counts = (0u64, 0u64);
    let mut tongits_counts = (0u64, 0u64);
    for row in breakdown_rows {
        let pair = (row.matches_played.max(0) as u64, row.wins.max(0) as u64);
        match parse_game_kind(&row.game) {
            GameKind::Wordy => wordy_counts = pair,
            GameKind::PusoyDos => pusoy_dos_counts = pair,
            GameKind::Tongits => tongits_counts = pair,
        }
    }

    let game_breakdown: Vec<PlayerGameBreakdown> = [
        (GameKind::Wordy, wordy_counts),
        (GameKind::PusoyDos, pusoy_dos_counts),
        (GameKind::Tongits, tongits_counts),
    ]
    .into_iter()
    .map(|(game, (matches_played, wins))| PlayerGameBreakdown {
        game,
        game_label: game.label(),
        matches_played,
        wins,
        win_rate: pct(wins, matches_played),
    })
    .collect();

    let total_played: u64 = game_breakdown.iter().map(|g| g.matches_played).sum();
    let total_wins: u64 = game_breakdown.iter().map(|g| g.wins).sum();
    let overall = PlayerOverallRecord {
        matches_played: total_played,
        wins: total_wins,
        losses: total_played.saturating_sub(total_wins),
        win_rate: pct(total_wins, total_played),
    };

    #[derive(Debug, db::FromRow)]
    struct PlayerWordySubsDbRow {
        round_wins: i64,
        valid_submissions: i64,
        total_submissions: i64,
        avg_valid_word_length: f64,
    }

    let wordy_subs: PlayerWordySubsDbRow = db::query!(
        "SELECT
            COUNT(CASE WHEN ws.is_winner THEN 1 END)::bigint AS round_wins,
            COUNT(CASE WHEN ws.is_valid THEN 1 END)::bigint AS valid_submissions,
            COUNT(ws.id)::bigint AS total_submissions,
            COALESCE(AVG(ws.length) FILTER (WHERE ws.is_valid), 0)::double precision AS avg_valid_word_length
        FROM wordy_submissions ws
        INNER JOIN matches m ON m.id = ws.match_id
        WHERE ws.player_id = {pid}
          AND m.status = 'completed'
          AND m.game = 'wordy'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .select_one_as()
    .await?
    .unwrap_or(PlayerWordySubsDbRow {
        round_wins: 0,
        valid_submissions: 0,
        total_submissions: 0,
        avg_valid_word_length: 0.0,
    });

    #[derive(Debug, db::FromRow)]
    struct LongestWordDbRow {
        word: String,
        length: i32,
    }

    let longest: Option<LongestWordDbRow> = db::query!(
        "SELECT LOWER(ws.word) AS word, ws.length
        FROM wordy_submissions ws
        INNER JOIN matches m ON m.id = ws.match_id
        WHERE ws.player_id = {pid}
          AND m.status = 'completed'
          AND m.game = 'wordy'
          AND ws.is_valid = true
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY ws.length DESC, COALESCE(ws.created_at, m.ended_at) ASC, ws.id ASC
        LIMIT 1"
    )
    .select_one_as()
    .await?;

    let (wordy_played, wordy_wins) = wordy_counts;
    let valid_submissions = wordy_subs.valid_submissions.max(0) as u64;
    let total_submissions = wordy_subs.total_submissions.max(0) as u64;

    let wordy_highlights = PlayerWordyHighlights {
        matches_played: wordy_played,
        match_wins: wordy_wins,
        round_wins: wordy_subs.round_wins.max(0) as u64,
        longest_valid_word: longest.as_ref().map(|l| l.word.clone()),
        longest_valid_word_length: longest.map(|l| l.length.max(0) as u32),
        avg_valid_word_length: round_1dp(wordy_subs.avg_valid_word_length),
        valid_submissions,
        total_submissions,
        valid_accuracy_pct: pct(valid_submissions, total_submissions),
    };

    let avg_loss_cards = db::query!(
        "SELECT COALESCE(AVG((entry->>'cards_remaining')::integer), 0)::double precision
        FROM matches m
        CROSS JOIN LATERAL jsonb_array_elements(
            CASE
                WHEN jsonb_typeof(m.state->'public'->'standings') = 'array'
                THEN m.state->'public'->'standings'
                ELSE '[]'::jsonb
            END
        ) AS entry
        WHERE m.status = 'completed'
          AND m.game = 'pusoy_dos'
          AND (entry->>'player_id')::bigint = {pid}
          AND entry->>'outcome' = 'loss'
          AND jsonb_typeof(entry->'cards_remaining') = 'number'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .scalar::<f64>()
    .await?
    .unwrap_or(0.0);

    let best_hand_row: Option<PusoyDosBestHandDbRow> = db::query!(
        "SELECT
            h.id,
            h.category,
            h.rank_score,
            h.cards,
            h.player_id,
            p.username,
            COALESCE(h.created_at, m.ended_at) AS achieved_at
        FROM pusoy_dos_hands h
        INNER JOIN matches m ON m.id = h.match_id
        INNER JOIN players p ON p.id = h.player_id
        WHERE h.player_id = {pid}
          AND m.status = 'completed'
          AND m.game = 'pusoy_dos'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY h.rank_score DESC, COALESCE(h.created_at, m.ended_at) ASC, h.id ASC
        LIMIT 1"
    )
    .select_one_as()
    .await?;

    let (pd_played, pd_wins) = pusoy_dos_counts;
    let pusoy_dos_highlights = PlayerPusoyDosHighlights {
        matches_played: pd_played,
        wins: pd_wins,
        win_rate: pct(pd_wins, pd_played),
        avg_cards_remaining_on_loss: round_1dp(avg_loss_cards),
        best_hand: best_hand_row.map(|row| PusoyDosBestHandRow {
            id: row.id as u64,
            rank: 1,
            category_label: pusoy_dos_category_label(&row.category),
            category: row.category,
            rank_score: row.rank_score,
            cards: row.cards,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        }),
    };

    #[derive(Debug, db::FromRow)]
    struct PlayerTongitsHandsDbRow {
        tongits_wins: i64,
        fight_wins: i64,
        times_burned: i64,
        fastest_tongits_turns: Option<i32>,
    }

    let tongits_hands: PlayerTongitsHandsDbRow = db::query!(
        "SELECT
            COUNT(CASE WHEN hr.is_winner = true AND hr.win_method = 'tongits' THEN 1 END)::bigint AS tongits_wins,
            COUNT(CASE WHEN hr.is_winner = true AND hr.win_method = 'fight' THEN 1 END)::bigint AS fight_wins,
            COUNT(CASE WHEN hr.is_burned = true THEN 1 END)::bigint AS times_burned,
            MIN(hr.turn_count) FILTER (WHERE hr.is_winner = true AND hr.win_method = 'tongits')::integer AS fastest_tongits_turns
        FROM tongits_hand_results hr
        INNER JOIN matches m ON m.id = hr.match_id
        WHERE hr.player_id = {pid}
          AND m.status = 'completed'
          AND m.game = 'tongits'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))"
    )
    .select_one_as()
    .await?
    .unwrap_or(PlayerTongitsHandsDbRow {
        tongits_wins: 0,
        fight_wins: 0,
        times_burned: 0,
        fastest_tongits_turns: None,
    });

    let tongits_streaks = tongits_longest_win_streaks(period, Some(player_id)).await?;
    let tongits_longest_streak = tongits_streaks.get(&pid).copied().unwrap_or(0);

    let best_meld_row: Option<TongitsBestMeldDbRow> = db::query!(
        "SELECT
            tm.id,
            tm.kind,
            tm.size,
            tm.cards,
            tm.player_id,
            p.username,
            COALESCE(tm.created_at, m.ended_at) AS achieved_at
        FROM tongits_melds tm
        INNER JOIN matches m ON m.id = tm.match_id
        INNER JOIN players p ON p.id = tm.player_id
        WHERE tm.player_id = {pid}
          AND m.status = 'completed'
          AND m.game = 'tongits'
          AND ((tm.kind = 'set' AND tm.size = 4) OR tm.kind = 'run')
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
        ORDER BY
            tm.size DESC,
            CASE WHEN tm.kind = 'set' THEN 0 ELSE 1 END ASC,
            COALESCE(tm.created_at, m.ended_at) ASC,
            tm.id ASC
        LIMIT 1"
    )
    .select_one_as()
    .await?;

    let (tg_played, tg_wins) = tongits_counts;
    let tongits_highlights = PlayerTongitsHighlights {
        matches_played: tg_played,
        wins: tg_wins,
        win_rate: pct(tg_wins, tg_played),
        tongits_wins: tongits_hands.tongits_wins.max(0) as u64,
        fight_wins: tongits_hands.fight_wins.max(0) as u64,
        times_burned: tongits_hands.times_burned.max(0) as u64,
        longest_win_streak: tongits_longest_streak,
        fastest_tongits_turns: tongits_hands.fastest_tongits_turns,
        best_meld: best_meld_row.map(|row| TongitsBestMeldRow {
            id: row.id as u64,
            rank: 1,
            kind: row.kind,
            size: row.size,
            cards: row.cards,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        }),
    };

    let recent_matches = recent_completed_matches(period, Some(player_id)).await?;

    Ok(PlayerProfileStats {
        overall,
        game_breakdown,
        wordy_highlights,
        pusoy_dos_highlights,
        tongits_highlights,
        recent_matches,
    })
}

pub async fn recent_completed_matches(
    period: StatsPeriod,
    player_id: Option<u64>,
) -> laravel::Result<Vec<RecentMatchView>> {
    let (is_all, start, end) = period_window(period)?;
    let filter_player = player_id.is_some();
    let target_player_id = player_id.unwrap_or(0) as i64;

    let matches: Vec<RecentMatchDbRow> = db::query!(
        "SELECT
            m.id,
            m.game,
            r.code AS room_code,
            m.winner_player_id,
            wp.username AS winner_username,
            COALESCE(m.ended_at, m.updated_at) AS ended_at
        FROM matches m
        INNER JOIN rooms r ON r.id = m.room_id
        LEFT JOIN players wp ON wp.id = m.winner_player_id
        WHERE m.status = 'completed'
          AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
          AND (NOT {filter_player} OR EXISTS (
              SELECT 1 FROM seats s2
              WHERE s2.match_id = m.id AND s2.player_id = {target_player_id}
          ))
        ORDER BY COALESCE(m.ended_at, m.updated_at) DESC, m.id DESC
        LIMIT {RECENT_MATCHES_LIMIT}"
    )
    .select_as()
    .await?;

    if matches.is_empty() {
        return Ok(Vec::new());
    }

    let match_ids: Vec<i64> = matches.iter().map(|m| m.id).collect();
    let seat_rows: Vec<MatchSeatDbRow> = db::query!(
        "SELECT
            s.match_id,
            s.player_id,
            p.username,
            s.placement,
            s.outcome
        FROM seats s
        INNER JOIN players p ON p.id = s.player_id
        WHERE s.match_id IN ({...match_ids})
        ORDER BY s.match_id, COALESCE(s.placement, 999) ASC, s.seat_order ASC"
    )
    .select_as()
    .await?;

    let mut seats_by_match: HashMap<i64, Vec<MatchSeatDbRow>> = HashMap::new();
    for seat in seat_rows {
        seats_by_match.entry(seat.match_id).or_default().push(seat);
    }

    Ok(matches
        .into_iter()
        .map(|m| {
            let game = parse_game_kind(&m.game);
            let winner_id = m.winner_player_id.map(|id| id as u64);
            let players: Vec<MatchPlayerSummary> = seats_by_match
                .remove(&m.id)
                .unwrap_or_default()
                .into_iter()
                .map(|s| {
                    let pid = s.player_id as u64;
                    MatchPlayerSummary {
                        player_id: pid,
                        username: s.username,
                        placement: s.placement,
                        outcome: s.outcome,
                        is_winner: winner_id == Some(pid),
                    }
                })
                .collect();
            let player_count = players.len();
            RecentMatchView {
                id: m.id as u64,
                game,
                game_label: game.label(),
                room_code: m.room_code,
                winner_id,
                winner_username: m.winner_username,
                player_count,
                ended_at: m.ended_at.to_string(),
                players,
            }
        })
        .collect())
}

pub fn parse_game_kind(raw: &str) -> GameKind {
    match raw {
        "pusoy_dos" => GameKind::PusoyDos,
        "tongits" => GameKind::Tongits,
        _ => GameKind::Wordy,
    }
}

#[derive(Debug, db::FromRow)]
struct OverallSummaryRow {
    total_matches: i64,
    active_players: i64,
    wordy_matches: i64,
    pusoy_dos_matches: i64,
    tongits_matches: i64,
}

#[derive(Debug, db::FromRow)]
struct OverallLeaderboardDbRow {
    player_id: i64,
    username: String,
    matches_played: i64,
    wins: i64,
}

#[derive(Debug, db::FromRow)]
struct RecentMatchDbRow {
    id: i64,
    game: String,
    room_code: String,
    winner_player_id: Option<i64>,
    winner_username: Option<String>,
    ended_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct MatchSeatDbRow {
    match_id: i64,
    player_id: i64,
    username: String,
    placement: Option<i32>,
    outcome: Option<String>,
}

#[derive(Debug, db::FromRow)]
struct WordySummaryDbRow {
    total_submissions: i64,
    total_valid_submissions: i64,
    avg_valid_word_length: f64,
}

#[derive(Debug, db::FromRow)]
struct WordyLeaderboardDbRow {
    player_id: i64,
    username: String,
    matches_played: i64,
    match_wins: i64,
    round_wins: i64,
    valid_submissions: i64,
    total_submissions: i64,
    avg_valid_word_length: f64,
}

#[derive(Debug, db::FromRow)]
struct WordyLongestWordDbRow {
    word: String,
    length: i32,
    player_id: i64,
    username: String,
    achieved_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct PusoyDosSummaryDbRow {
    total_matches: i64,
    total_five_card_hands: i64,
    avg_cards_remaining_on_loss: f64,
}

#[derive(Debug, db::FromRow)]
struct PusoyDosLeaderboardDbRow {
    player_id: i64,
    username: String,
    matches_played: i64,
    wins: i64,
    avg_cards_remaining_on_loss: f64,
}

#[derive(Debug, db::FromRow)]
struct PusoyDosBestHandDbRow {
    id: i64,
    category: String,
    rank_score: i64,
    cards: serde_json::Value,
    player_id: i64,
    username: String,
    achieved_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct TongitsSummaryDbRow {
    total_matches: i64,
    total_tongits_wins: i64,
    total_fight_wins: i64,
    total_burns: i64,
    fastest_tongits_turns: Option<i32>,
}

#[derive(Debug, db::FromRow)]
struct TongitsLeaderboardDbRow {
    player_id: i64,
    username: String,
    matches_played: i64,
    match_wins: i64,
    tongits_wins: i64,
    fight_wins: i64,
    stock_out_wins: i64,
    times_burned: i64,
}

#[derive(Debug, db::FromRow)]
struct TongitsStreakDbRow {
    player_id: i64,
    is_win: bool,
}

#[derive(Debug, db::FromRow)]
struct TongitsFastestWinDbRow {
    match_id: i64,
    turn_count: i32,
    player_id: i64,
    username: String,
    achieved_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct TongitsBestMeldDbRow {
    id: i64,
    kind: String,
    size: i32,
    cards: serde_json::Value,
    player_id: i64,
    username: String,
    achieved_at: Timestamp,
}

async fn tongits_longest_win_streaks(
    period: StatsPeriod,
    player_id: Option<u64>,
) -> laravel::Result<HashMap<i64, u64>> {
    let (is_all, start, end) = period_window(period)?;
    let filter_player = player_id.is_some();
    let target_player_id = player_id.unwrap_or(0) as i64;

    let rows: Vec<TongitsStreakDbRow> = db::query!(
        "SELECT
            ordered.player_id,
            ordered.is_win
        FROM (
            SELECT DISTINCT
                s.player_id,
                m.id AS match_id,
                COALESCE(m.winner_player_id = s.player_id, false) AS is_win,
                COALESCE(m.ended_at, m.updated_at) AS match_time
            FROM seats s
            INNER JOIN matches m ON m.id = s.match_id
            WHERE m.status = 'completed'
              AND m.game = 'tongits'
              AND ({is_all} OR (m.ended_at >= {start} AND m.ended_at < {end}))
              AND (NOT {filter_player} OR s.player_id = {target_player_id})
        ) ordered
        ORDER BY ordered.player_id ASC, ordered.match_time ASC, ordered.match_id ASC"
    )
    .select_as()
    .await?;

    let mut current_streaks: HashMap<i64, u64> = HashMap::new();
    let mut best_streaks: HashMap<i64, u64> = HashMap::new();

    for row in rows {
        let current = current_streaks.entry(row.player_id).or_insert(0);
        let best = best_streaks.entry(row.player_id).or_insert(0);
        if row.is_win {
            *current += 1;
            if *current > *best {
                *best = *current;
            }
        } else {
            *current = 0;
        }
    }

    Ok(best_streaks)
}

fn map_best_meld_rows(rows: Vec<TongitsBestMeldDbRow>) -> Vec<TongitsBestMeldRow> {
    rows.into_iter()
        .enumerate()
        .map(|(idx, row)| TongitsBestMeldRow {
            id: row.id as u64,
            rank: idx + 1,
            kind: row.kind,
            size: row.size,
            cards: row.cards,
            player_id: row.player_id as u64,
            username: row.username,
            achieved_at: row.achieved_at.to_string(),
        })
        .collect()
}

fn pusoy_dos_category_label(category: &str) -> &'static str {
    match category {
        "straight" => "Straight",
        "flush" => "Flush",
        "full_house" => "Full House",
        "four_of_a_kind" => "Four of a Kind",
        "straight_flush" => "Straight Flush",
        "royal_flush" => "Royal Flush",
        _ => "Five-Card Hand",
    }
}
