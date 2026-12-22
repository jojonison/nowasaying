use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::games::wordy::wordlist::{RackGenerator, Wordlist};
use crate::models::{SeatOutcome, WordySettings};

pub const GRACE_WINDOW_MS: i64 = 1_000;
pub const NEXT_ROUND_DELAY_MS: i64 = 8_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordyPhase {
    Playing,
    BetweenRounds,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionInvalidReason {
    Empty,
    InvalidCharacters,
    TooShort,
    NotInRack,
    NotInWordlist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordyTieReason {
    NoValidWords,
    TiedLongest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyPublicState {
    pub phase: WordyPhase,
    pub round_number: u32,
    pub rack: Vec<char>,
    pub settings: WordySettings,
    pub round_started_at_ms: i64,
    pub round_ends_at_ms: i64,
    pub grace_ends_at_ms: i64,
    pub next_round_at_ms: Option<i64>,
    pub scores: BTreeMap<u64, u32>,
    pub active_player_ids: Vec<u64>,
    pub locked_player_ids: Vec<u64>,
    pub submitted_count: usize,
    pub ready_player_ids: Vec<u64>,
    pub last_round: Option<RoundResult>,
    pub winner_player_id: Option<u64>,
    pub standings: Vec<StandingsEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyPrivateSubmission {
    pub word: String,
    pub locked: bool,
    pub submitted_at_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyPrivateState {
    pub submissions: BTreeMap<u64, WordyPrivateSubmission>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordyMatchState {
    pub public: WordyPublicState,
    pub private: WordyPrivateState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyMySubmission {
    pub word: String,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundSubmissionResult {
    pub player_id: u64,
    pub word: String,
    pub length: usize,
    pub is_valid: bool,
    pub is_winner: bool,
    pub invalid_reason: Option<SubmissionInvalidReason>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResult {
    pub round_number: u32,
    pub rack: Vec<char>,
    pub winner_player_id: Option<u64>,
    pub winning_word: Option<String>,
    pub is_tied: bool,
    pub tie_reason: Option<WordyTieReason>,
    pub results: Vec<RoundSubmissionResult>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingsEntry {
    pub player_id: u64,
    pub score: u32,
    pub placement: i32,
    pub is_forfeited: bool,
    pub outcome: SeatOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundOutcome {
    NoChange,
    SubmissionSaved,
    SubmissionLocked,
    SubmissionIgnoredLate,
    SubmissionIgnoredAlreadyLocked,
    Revealed { completed: bool },
    MarkedReady,
    NextRoundStarted,
    Forfeited { completed: bool },
}

#[derive(Clone, Debug)]
pub struct WordyActionResult {
    pub outcome: RoundOutcome,
    pub revealed_round: Option<RoundResult>,
}

pub fn build_initial_state(
    player_ids: &[u64],
    settings: WordySettings,
    now_ms: i64,
    rack_generator: &dyn RackGenerator,
) -> WordyMatchState {
    let rack = deal_rack(rack_generator, settings.rack_size as usize);
    let round_ends_at_ms = now_ms + (settings.round_seconds as i64) * 1_000;
    let scores = player_ids.iter().copied().map(|id| (id, 0)).collect();

    WordyMatchState {
        public: WordyPublicState {
            phase: WordyPhase::Playing,
            round_number: 1,
            rack,
            settings,
            round_started_at_ms: now_ms,
            round_ends_at_ms,
            grace_ends_at_ms: round_ends_at_ms + GRACE_WINDOW_MS,
            next_round_at_ms: None,
            scores,
            active_player_ids: player_ids.to_vec(),
            locked_player_ids: Vec::new(),
            submitted_count: 0,
            ready_player_ids: Vec::new(),
            last_round: None,
            winner_player_id: None,
            standings: Vec::new(),
        },
        private: WordyPrivateState::default(),
    }
}

pub fn project_my_submission(state: &WordyMatchState, player_id: u64) -> Option<WordyMySubmission> {
    if state.public.phase != WordyPhase::Playing {
        return None;
    }
    state.private.submissions.get(&player_id).map(|s| WordyMySubmission {
        word: s.word.clone(),
        locked: s.locked,
    })
}

pub fn apply_submission(
    state: &mut WordyMatchState,
    player_id: u64,
    raw_word: &str,
    lock: bool,
    now_ms: i64,
    wordlist: &dyn Wordlist,
) -> WordyActionResult {
    if state.public.phase != WordyPhase::Playing || !state.public.active_player_ids.contains(&player_id) {
        return WordyActionResult {
            outcome: RoundOutcome::NoChange,
            revealed_round: None,
        };
    }

    if now_ms > state.public.grace_ends_at_ms {
        let revealed = resolve_round(state, now_ms, wordlist);
        return WordyActionResult {
            outcome: RoundOutcome::SubmissionIgnoredLate,
            revealed_round: Some(revealed),
        };
    }

    if state.private.submissions.get(&player_id).is_some_and(|s| s.locked) {
        return WordyActionResult {
            outcome: RoundOutcome::SubmissionIgnoredAlreadyLocked,
            revealed_round: None,
        };
    }

    let cleaned = raw_word.trim().to_ascii_lowercase();
    state.private.submissions.insert(
        player_id,
        WordyPrivateSubmission {
            word: cleaned,
            locked: lock,
            submitted_at_ms: now_ms,
        },
    );

    if lock && !state.public.locked_player_ids.contains(&player_id) {
        state.public.locked_player_ids.push(player_id);
    }
    refresh_submitted_count(state);

    if all_active_locked(state) {
        let revealed = resolve_round(state, now_ms, wordlist);
        let completed = state.public.phase == WordyPhase::Completed;
        return WordyActionResult {
            outcome: RoundOutcome::Revealed { completed },
            revealed_round: Some(revealed),
        };
    }

    WordyActionResult {
        outcome: if lock {
            RoundOutcome::SubmissionLocked
        } else {
            RoundOutcome::SubmissionSaved
        },
        revealed_round: None,
    }
}

pub fn mark_ready(
    state: &mut WordyMatchState,
    player_id: u64,
    now_ms: i64,
    rack_generator: &dyn RackGenerator,
) -> WordyActionResult {
    if state.public.phase != WordyPhase::BetweenRounds || !state.public.active_player_ids.contains(&player_id) {
        return WordyActionResult {
            outcome: RoundOutcome::NoChange,
            revealed_round: None,
        };
    }

    if !state.public.ready_player_ids.contains(&player_id) {
        state.public.ready_player_ids.push(player_id);
    }

    if all_active_ready(state) {
        start_next_round(state, now_ms, rack_generator);
        return WordyActionResult {
            outcome: RoundOutcome::NextRoundStarted,
            revealed_round: None,
        };
    }

    WordyActionResult {
        outcome: RoundOutcome::MarkedReady,
        revealed_round: None,
    }
}

pub fn advance_if_due(
    state: &mut WordyMatchState,
    now_ms: i64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> WordyActionResult {
    match state.public.phase {
        WordyPhase::Playing => {
            if now_ms > state.public.grace_ends_at_ms || all_active_locked(state) {
                let revealed = resolve_round(state, now_ms, wordlist);
                let completed = state.public.phase == WordyPhase::Completed;
                WordyActionResult {
                    outcome: RoundOutcome::Revealed { completed },
                    revealed_round: Some(revealed),
                }
            } else {
                WordyActionResult {
                    outcome: RoundOutcome::NoChange,
                    revealed_round: None,
                }
            }
        }
        WordyPhase::BetweenRounds => {
            let expired = state.public.next_round_at_ms.is_some_and(|deadline| now_ms >= deadline);
            if expired || all_active_ready(state) {
                start_next_round(state, now_ms, rack_generator);
                WordyActionResult {
                    outcome: RoundOutcome::NextRoundStarted,
                    revealed_round: None,
                }
            } else {
                WordyActionResult {
                    outcome: RoundOutcome::NoChange,
                    revealed_round: None,
                }
            }
        }
        WordyPhase::Completed => WordyActionResult {
            outcome: RoundOutcome::NoChange,
            revealed_round: None,
        },
    }
}

pub fn apply_forfeit(
    state: &mut WordyMatchState,
    player_id: u64,
    now_ms: i64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> WordyActionResult {
    if state.public.phase == WordyPhase::Completed {
        return WordyActionResult {
            outcome: RoundOutcome::NoChange,
            revealed_round: None,
        };
    }

    state.public.active_player_ids.retain(|&id| id != player_id);
    state.public.locked_player_ids.retain(|&id| id != player_id);
    state.public.ready_player_ids.retain(|&id| id != player_id);
    refresh_submitted_count(state);

    if state.public.active_player_ids.len() <= 1 {
        let winner = state.public.active_player_ids.first().copied();
        complete_match(state, winner);
        return WordyActionResult {
            outcome: RoundOutcome::Forfeited { completed: true },
            revealed_round: None,
        };
    }

    match state.public.phase {
        WordyPhase::Playing if all_active_locked(state) => {
            let revealed = resolve_round(state, now_ms, wordlist);
            let completed = state.public.phase == WordyPhase::Completed;
            WordyActionResult {
                outcome: RoundOutcome::Forfeited { completed },
                revealed_round: Some(revealed),
            }
        }
        WordyPhase::BetweenRounds if all_active_ready(state) => {
            start_next_round(state, now_ms, rack_generator);
            WordyActionResult {
                outcome: RoundOutcome::Forfeited { completed: false },
                revealed_round: None,
            }
        }
        _ => WordyActionResult {
            outcome: RoundOutcome::Forfeited { completed: false },
            revealed_round: None,
        },
    }
}

pub fn evaluate_submission(
    raw_word: &str,
    rack: &[char],
    wordlist: &dyn Wordlist,
) -> (bool, Option<SubmissionInvalidReason>) {
    let word = raw_word.trim();
    if word.is_empty() {
        return (false, Some(SubmissionInvalidReason::Empty));
    }
    if !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return (false, Some(SubmissionInvalidReason::InvalidCharacters));
    }
    let normalized = word.to_ascii_lowercase();
    if normalized.len() < 2 {
        return (false, Some(SubmissionInvalidReason::TooShort));
    }
    if !fits_single_use_rack(&normalized, rack) {
        return (false, Some(SubmissionInvalidReason::NotInRack));
    }
    if !wordlist.contains(&normalized) {
        return (false, Some(SubmissionInvalidReason::NotInWordlist));
    }
    (true, None)
}

fn fits_single_use_rack(word_lower: &str, rack: &[char]) -> bool {
    let mut counts = [0u16; 26];
    for ch in rack {
        if ch.is_ascii_alphabetic() {
            let idx = (ch.to_ascii_lowercase() as u8 - b'a') as usize;
            counts[idx] += 1;
        }
    }
    for byte in word_lower.bytes() {
        let idx = (byte - b'a') as usize;
        if counts[idx] == 0 {
            return false;
        }
        counts[idx] -= 1;
    }
    true
}

fn resolve_round(state: &mut WordyMatchState, now_ms: i64, wordlist: &dyn Wordlist) -> RoundResult {
    let mut results = Vec::with_capacity(state.public.active_player_ids.len());
    let mut best_len = 0usize;
    let mut valid_count = 0usize;

    for &player_id in &state.public.active_player_ids {
        let raw = state
            .private
            .submissions
            .get(&player_id)
            .map(|s| s.word.as_str())
            .unwrap_or("");
        let word = raw.trim().to_ascii_lowercase();
        let (is_valid, invalid_reason) = evaluate_submission(&word, &state.public.rack, wordlist);
        if is_valid {
            valid_count += 1;
            best_len = best_len.max(word.len());
        }
        results.push(RoundSubmissionResult {
            player_id,
            length: word.len(),
            word,
            is_valid,
            is_winner: false,
            invalid_reason,
        });
    }

    let (winner_player_id, winning_word, is_tied, tie_reason) = if valid_count == 0 {
        (None, None, true, Some(WordyTieReason::NoValidWords))
    } else {
        let longest_indices: Vec<usize> = results
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_valid && r.length == best_len)
            .map(|(i, _)| i)
            .collect();

        if longest_indices.len() == 1 {
            let winner_idx = longest_indices[0];
            results[winner_idx].is_winner = true;
            let winner_id = results[winner_idx].player_id;
            let win_word = results[winner_idx].word.clone();
            *state.public.scores.entry(winner_id).or_insert(0) += 1;
            (Some(winner_id), Some(win_word), false, None)
        } else {
            (None, None, true, Some(WordyTieReason::TiedLongest))
        }
    };

    let round_result = RoundResult {
        round_number: state.public.round_number,
        rack: state.public.rack.clone(),
        winner_player_id,
        winning_word,
        is_tied,
        tie_reason,
        results,
    };

    state.public.last_round = Some(round_result.clone());
    state.private.submissions.clear();
    state.public.locked_player_ids.clear();
    state.public.submitted_count = 0;
    state.public.ready_player_ids.clear();

    let match_winner = winner_player_id
        .filter(|&id| state.public.scores.get(&id).copied().unwrap_or(0) >= state.public.settings.target_wins as u32);

    if let Some(winner_id) = match_winner {
        complete_match(state, Some(winner_id));
    } else {
        state.public.phase = WordyPhase::BetweenRounds;
        state.public.next_round_at_ms = Some(now_ms + NEXT_ROUND_DELAY_MS);
    }

    round_result
}

fn start_next_round(state: &mut WordyMatchState, now_ms: i64, rack_generator: &dyn RackGenerator) {
    state.public.phase = WordyPhase::Playing;
    state.public.round_number += 1;
    state.public.rack = deal_rack(rack_generator, state.public.settings.rack_size as usize);
    state.public.round_started_at_ms = now_ms;
    let ends_at = now_ms + (state.public.settings.round_seconds as i64) * 1_000;
    state.public.round_ends_at_ms = ends_at;
    state.public.grace_ends_at_ms = ends_at + GRACE_WINDOW_MS;
    state.public.next_round_at_ms = None;
    state.public.locked_player_ids.clear();
    state.public.submitted_count = 0;
    state.public.ready_player_ids.clear();
    state.private.submissions.clear();
}

fn complete_match(state: &mut WordyMatchState, winner_player_id: Option<u64>) {
    state.public.phase = WordyPhase::Completed;
    state.public.winner_player_id = winner_player_id;
    state.public.next_round_at_ms = None;
    state.public.ready_player_ids.clear();

    let mut ranked: Vec<(u64, u32, bool)> = state
        .public
        .scores
        .iter()
        .map(|(&player_id, &score)| {
            let is_forfeited = !state.public.active_player_ids.contains(&player_id);
            (player_id, score, is_forfeited)
        })
        .collect();

    ranked.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then_with(|| (Some(b.0) == winner_player_id).cmp(&(Some(a.0) == winner_player_id)))
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.cmp(&b.0))
    });

    let mut standings = Vec::with_capacity(ranked.len());
    let mut current_placement = 0i32;
    let mut prev_key: Option<(u32, bool, bool)> = None;

    for (idx, (player_id, score, is_forfeited)) in ranked.into_iter().enumerate() {
        let is_winner = Some(player_id) == winner_player_id;
        let key = (score, is_forfeited, is_winner);
        if prev_key != Some(key) {
            current_placement = (idx + 1) as i32;
            prev_key = Some(key);
        }
        let outcome = if is_forfeited {
            SeatOutcome::Forfeited
        } else if is_winner {
            SeatOutcome::Win
        } else {
            SeatOutcome::Loss
        };
        standings.push(StandingsEntry {
            player_id,
            score,
            placement: current_placement,
            is_forfeited,
            outcome,
        });
    }

    state.public.standings = standings;
}

fn deal_rack(rack_generator: &dyn RackGenerator, size: usize) -> Vec<char> {
    rack_generator
        .generate(size)
        .into_iter()
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn all_active_locked(state: &WordyMatchState) -> bool {
    !state.public.active_player_ids.is_empty()
        && state
            .public
            .active_player_ids
            .iter()
            .all(|id| state.public.locked_player_ids.contains(id))
}

fn all_active_ready(state: &WordyMatchState) -> bool {
    !state.public.active_player_ids.is_empty()
        && state
            .public
            .active_player_ids
            .iter()
            .all(|id| state.public.ready_player_ids.contains(id))
}

fn refresh_submitted_count(state: &mut WordyMatchState) {
    state.public.submitted_count = state
        .public
        .active_player_ids
        .iter()
        .filter(|id| {
            state
                .private
                .submissions
                .get(id)
                .is_some_and(|s| !s.word.trim().is_empty())
        })
        .count();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::wordy::wordlist::WordlistService;

    struct FixedRack(Vec<char>);

    impl RackGenerator for FixedRack {
        fn generate(&self, _size: usize) -> Vec<char> {
            self.0.clone()
        }
    }

    fn settings(round_seconds: u16, target_wins: u8) -> WordySettings {
        WordySettings {
            rack_size: 7,
            round_seconds,
            target_wins,
        }
    }

    #[test]
    fn validates_min_length_single_use_tiles_and_wordlist() {
        let rack = vec!['C', 'A', 'T', 'S', 'E', 'R', 'O'];
        let words = WordlistService::from_words(["a", "at", "cat", "cats", "cart", "carrot", "crates"]);

        assert_eq!(
            evaluate_submission("", &rack, &words),
            (false, Some(SubmissionInvalidReason::Empty))
        );
        assert_eq!(
            evaluate_submission("a", &rack, &words),
            (false, Some(SubmissionInvalidReason::TooShort))
        );
        assert_eq!(
            evaluate_submission("cat!", &rack, &words),
            (false, Some(SubmissionInvalidReason::InvalidCharacters))
        );
        assert_eq!(
            evaluate_submission("carrot", &rack, &words),
            (false, Some(SubmissionInvalidReason::NotInRack))
        );
        assert_eq!(
            evaluate_submission("zest", &rack, &words),
            (false, Some(SubmissionInvalidReason::NotInRack))
        );
        assert_eq!(
            evaluate_submission("tser", &rack, &words),
            (false, Some(SubmissionInvalidReason::NotInWordlist))
        );
        assert_eq!(evaluate_submission("AT", &rack, &words), (true, None));
        assert_eq!(evaluate_submission("crates", &rack, &words), (true, None));
    }

    #[test]
    fn sole_longest_valid_word_wins_point_and_completes_at_target() {
        let rack = FixedRack(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']);
        let words = WordlistService::from_words(["cat", "crates", "roast"]);
        let mut state = build_initial_state(&[1, 2], settings(10, 1), 1_000, &rack);

        let r1 = apply_submission(&mut state, 1, "crates", true, 3_000, &words);
        assert_eq!(r1.outcome, RoundOutcome::SubmissionLocked);
        assert_eq!(state.public.phase, WordyPhase::Playing);
        assert_eq!(project_my_submission(&state, 1).unwrap().word, "crates");
        assert!(project_my_submission(&state, 2).is_none());

        let r2 = apply_submission(&mut state, 2, "roast", true, 4_000, &words);
        assert_eq!(r2.outcome, RoundOutcome::Revealed { completed: true });
        assert_eq!(state.public.phase, WordyPhase::Completed);
        assert_eq!(state.public.winner_player_id, Some(1));
        assert_eq!(state.public.scores.get(&1), Some(&1));
        assert_eq!(state.public.scores.get(&2), Some(&0));

        let round = r2.revealed_round.unwrap();
        assert!(!round.is_tied);
        assert_eq!(round.winning_word.as_deref(), Some("crates"));
        assert_eq!(state.public.standings[0].player_id, 1);
        assert_eq!(state.public.standings[0].placement, 1);
        assert_eq!(state.public.standings[0].outcome, SeatOutcome::Win);
        assert_eq!(state.public.standings[1].player_id, 2);
        assert_eq!(state.public.standings[1].placement, 2);
        assert_eq!(state.public.standings[1].outcome, SeatOutcome::Loss);
    }

    #[test]
    fn tied_longest_and_zero_valid_words_produce_tied_round_with_no_points() {
        let rack = FixedRack(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']);
        let words = WordlistService::from_words(["star", "rats"]);

        let mut tied_state = build_initial_state(&[1, 2], settings(10, 3), 0, &rack);
        apply_submission(&mut tied_state, 1, "star", true, 1_000, &words);
        let res = apply_submission(&mut tied_state, 2, "rats", true, 1_500, &words);
        let round = res.revealed_round.unwrap();
        assert!(round.is_tied);
        assert_eq!(round.tie_reason, Some(WordyTieReason::TiedLongest));
        assert_eq!(round.winner_player_id, None);
        assert_eq!(tied_state.public.scores.get(&1), Some(&0));
        assert_eq!(tied_state.public.scores.get(&2), Some(&0));
        assert_eq!(tied_state.public.phase, WordyPhase::BetweenRounds);
        assert_eq!(tied_state.public.next_round_at_ms, Some(1_500 + NEXT_ROUND_DELAY_MS));

        let mut none_state = build_initial_state(&[1, 2], settings(10, 3), 0, &rack);
        apply_submission(&mut none_state, 1, "zzzz", true, 1_000, &words);
        let res = apply_submission(&mut none_state, 2, "a", true, 2_000, &words);
        let round = res.revealed_round.unwrap();
        assert!(round.is_tied);
        assert_eq!(round.tie_reason, Some(WordyTieReason::NoValidWords));
        assert_eq!(none_state.public.scores.get(&1), Some(&0));
        assert_eq!(none_state.public.scores.get(&2), Some(&0));
    }

    #[test]
    fn grace_window_accepts_autosubmit_and_ignores_late_submission() {
        let rack = FixedRack(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']);
        let words = WordlistService::from_words(["cat", "crates"]);
        let mut state = build_initial_state(&[1, 2], settings(10, 3), 0, &rack);

        // Within 1s grace window (ends_at = 10_000, grace_ends_at = 11_000).
        let in_grace = apply_submission(&mut state, 1, "cat", false, 10_900, &words);
        assert_eq!(in_grace.outcome, RoundOutcome::SubmissionSaved);

        // After grace window: rejected and triggers reveal keeping "cat" intact.
        let late = apply_submission(&mut state, 1, "crates", true, 11_001, &words);
        assert_eq!(late.outcome, RoundOutcome::SubmissionIgnoredLate);
        let revealed = late.revealed_round.unwrap();
        assert_eq!(revealed.winner_player_id, Some(1));
        assert_eq!(revealed.winning_word.as_deref(), Some("cat"));
    }

    #[test]
    fn ready_starts_next_round_early_and_forfeit_resolves_remaining_players() {
        let rack = FixedRack(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']);
        let words = WordlistService::from_words(["cat"]);
        let mut state = build_initial_state(&[1, 2, 3], settings(10, 3), 0, &rack);

        apply_submission(&mut state, 1, "cat", true, 1_000, &words);
        apply_submission(&mut state, 2, "xx", true, 1_000, &words);
        let f = apply_forfeit(&mut state, 3, 2_000, &words, &rack);
        assert_eq!(f.outcome, RoundOutcome::Forfeited { completed: false });
        assert_eq!(state.public.phase, WordyPhase::BetweenRounds);

        let r1 = mark_ready(&mut state, 1, 3_000, &rack);
        assert_eq!(r1.outcome, RoundOutcome::MarkedReady);
        let r2 = mark_ready(&mut state, 2, 3_500, &rack);
        assert_eq!(r2.outcome, RoundOutcome::NextRoundStarted);
        assert_eq!(state.public.phase, WordyPhase::Playing);
        assert_eq!(state.public.round_number, 2);

        let last = apply_forfeit(&mut state, 2, 4_000, &words, &rack);
        assert_eq!(last.outcome, RoundOutcome::Forfeited { completed: true });
        assert_eq!(state.public.phase, WordyPhase::Completed);
        assert_eq!(state.public.winner_player_id, Some(1));
    }
}
