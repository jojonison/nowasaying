use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::games::cards::{Card, Rank};
use crate::models::{PusoyDosSettings, SeatStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlushTiebreak {
    RankFirst,
    SuitFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StraightOrder {
    AceHigh,
    AceLow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndMode {
    FirstOut,
    PlayToLast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosRules {
    pub flush_tiebreak: FlushTiebreak,
    pub straight_order: StraightOrder,
    pub bombs_enabled: bool,
    pub end_mode: EndMode,
}

impl Default for PusoyDosRules {
    fn default() -> Self {
        Self {
            flush_tiebreak: FlushTiebreak::RankFirst,
            straight_order: StraightOrder::AceHigh,
            bombs_enabled: false,
            end_mode: EndMode::FirstOut,
        }
    }
}

impl From<&PusoyDosSettings> for PusoyDosRules {
    fn from(settings: &PusoyDosSettings) -> Self {
        let flush_tiebreak = match settings.flush_tiebreak.as_str() {
            "suit_first" => FlushTiebreak::SuitFirst,
            _ => FlushTiebreak::RankFirst,
        };
        let straight_order = match settings.straight_order.as_str() {
            "ace_low" => StraightOrder::AceLow,
            _ => StraightOrder::AceHigh,
        };
        let end_mode = match settings.end_mode.as_str() {
            "play_to_last" => EndMode::PlayToLast,
            _ => EndMode::FirstOut,
        };
        Self {
            flush_tiebreak,
            straight_order,
            bombs_enabled: settings.bombs_enabled,
            end_mode,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiveCardCategory {
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
    RoyalFlush,
}

impl FiveCardCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Flush => "flush",
            Self::FullHouse => "full_house",
            Self::FourOfAKind => "four_of_a_kind",
            Self::StraightFlush => "straight_flush",
            Self::RoyalFlush => "royal_flush",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Flush => "Flush",
            Self::FullHouse => "Full House",
            Self::FourOfAKind => "Four of a Kind",
            Self::StraightFlush => "Straight Flush",
            Self::RoyalFlush => "Royal Flush",
        }
    }

    fn base_score(self) -> i64 {
        match self {
            Self::Straight => 100_000_000,
            Self::Flush => 200_000_000,
            Self::FullHouse => 300_000_000,
            Self::FourOfAKind => 400_000_000,
            Self::StraightFlush => 500_000_000,
            Self::RoyalFlush => 600_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Combo {
    Single(Card),
    Pair([Card; 2]),
    Triple([Card; 3]),
    FiveCard {
        category: FiveCardCategory,
        cards: [Card; 5],
        rank_score: i64,
    },
}

impl Combo {
    pub fn card_count(&self) -> usize {
        match self {
            Self::Single(_) => 1,
            Self::Pair(_) => 2,
            Self::Triple(_) => 3,
            Self::FiveCard { .. } => 5,
        }
    }

    pub fn category_code(&self) -> &'static str {
        match self {
            Self::Single(_) => "single",
            Self::Pair(_) => "pair",
            Self::Triple(_) => "triple",
            Self::FiveCard { category, .. } => category.as_str(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Single(card) => format!("Single {}", card.display_pretty()),
            Self::Pair(cards) => format!("Pair of {}s", cards[0].rank.code()),
            Self::Triple(cards) => format!("Triple {}s", cards[0].rank.code()),
            Self::FiveCard { category, cards, .. } => {
                let top = highest_card(cards);
                match category {
                    FiveCardCategory::RoyalFlush => format!("Royal Flush ({})", top.suit.symbol()),
                    _ => format!("{} ({} high)", category.label(), top.rank.code()),
                }
            }
        }
    }

    pub fn five_card_category(&self) -> Option<FiveCardCategory> {
        match self {
            Self::FiveCard { category, .. } => Some(*category),
            _ => None,
        }
    }

    pub fn rank_score(&self) -> Option<i64> {
        match self {
            Self::FiveCard { rank_score, .. } => Some(*rank_score),
            _ => None,
        }
    }

    pub fn sorted_cards(&self) -> Vec<Card> {
        match self {
            Self::Single(c) => vec![*c],
            Self::Pair(cs) => cs.to_vec(),
            Self::Triple(cs) => cs.to_vec(),
            Self::FiveCard { cards, .. } => cards.to_vec(),
        }
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum PlayError {
    #[error("Pusoy Dos requires between 2 and 10 players.")]
    InvalidPlayerCount,
    #[error("Deck must contain 52 cards.")]
    InvalidDeckSize,
    #[error("Match is already completed.")]
    MatchCompleted,
    #[error("It is not your turn.")]
    NotYourTurn,
    #[error("You must play at least one card.")]
    EmptyPlay,
    #[error("Duplicate cards are not allowed in a play.")]
    DuplicateCards,
    #[error("You do not hold all of the selected cards.")]
    CardNotInHand,
    #[error("Your opening play must include {0}.")]
    MustIncludeOpeningCard(String),
    #[error("That combination of cards is not valid in Pusoy Dos.")]
    InvalidCombo,
    #[error("Your play must match the current trick size ({expected} card(s)).")]
    WrongCardCount { expected: usize },
    #[error("Your play does not beat the current trick.")]
    DoesNotBeatTrick,
    #[error("You hold Control and cannot pass. Lead any legal combination.")]
    CannotPassWithControl,
    #[error("Seat not found in match.")]
    SeatNotFound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatAction {
    Played,
    Passed,
    Skipped,
    Forfeited,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosTrick {
    pub lead_seat_id: u64,
    pub last_seat_id: u64,
    pub last_combo_label: String,
    pub last_category: String,
    pub last_cards: Vec<Card>,
    pub play_count: usize,
    pub consecutive_passes: usize,
    pub passed_seat_ids: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosActionEvent {
    pub seat_id: u64,
    pub action: String,
    pub label: String,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingEntry {
    pub seat_id: u64,
    pub player_id: u64,
    pub placement: i32,
    pub outcome: String,
    pub cards_remaining: usize,
    pub highest_card: Option<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosPublicState {
    pub phase: String,
    pub rules: PusoyDosRules,
    pub excluded_cards: Vec<Card>,
    pub opening_card: Card,
    pub must_include_card: Option<Card>,
    pub current_seat_id: Option<u64>,
    pub control_seat_id: Option<u64>,
    pub trick: Option<PusoyDosTrick>,
    pub seat_card_counts: BTreeMap<u64, usize>,
    pub seat_last_actions: BTreeMap<u64, SeatAction>,
    pub finished_seat_ids: Vec<u64>,
    pub events: Vec<PusoyDosActionEvent>,
    pub standings: Vec<StandingEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosPrivateState {
    pub hands: BTreeMap<u64, Vec<Card>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PusoyDosState {
    pub public: PusoyDosPublicState,
    pub private: PusoyDosPrivateState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatSnapshot {
    pub id: u64,
    pub player_id: u64,
    pub status: SeatStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayOutcome {
    pub state: PusoyDosState,
    pub combo: Combo,
    pub completed: bool,
    pub winner_player_id: Option<u64>,
    pub standings: Vec<StandingEntry>,
    pub trick_cleared: bool,
}

pub fn pusoy_rank_cmp(a: Card, b: Card) -> Ordering {
    a.rank
        .pusoy_order()
        .cmp(&b.rank.pusoy_order())
        .then_with(|| a.suit.pusoy_order().cmp(&b.suit.pusoy_order()))
}

pub fn sort_hand(cards: &mut [Card]) {
    cards.sort_by(|a, b| pusoy_rank_cmp(*a, *b));
}

pub fn deal_game(seat_ids: &[u64], deck: Vec<Card>, rules: &PusoyDosRules) -> Result<PusoyDosState, PlayError> {
    let player_count = seat_ids.len();
    if !(2..=10).contains(&player_count) {
        return Err(PlayError::InvalidPlayerCount);
    }
    if deck.len() != 52 {
        return Err(PlayError::InvalidDeckSize);
    }

    let cards_per_seat = if player_count <= 4 { 13 } else { 52 / player_count };
    let dealt_total = cards_per_seat * player_count;

    let mut hands: BTreeMap<u64, Vec<Card>> = seat_ids
        .iter()
        .map(|id| (*id, Vec::with_capacity(cards_per_seat)))
        .collect();

    for (idx, card) in deck.iter().take(dealt_total).enumerate() {
        let seat_id = seat_ids[idx % player_count];
        hands.get_mut(&seat_id).unwrap().push(*card);
    }

    let mut excluded_cards: Vec<Card> = deck.into_iter().skip(dealt_total).collect();
    sort_hand(&mut excluded_cards);

    let mut lowest: Option<(Card, u64)> = None;
    let mut seat_card_counts = BTreeMap::new();

    for seat_id in seat_ids {
        let hand = hands.get_mut(seat_id).unwrap();
        sort_hand(hand);
        seat_card_counts.insert(*seat_id, hand.len());
        if let Some(&first) = hand.first() {
            match lowest {
                None => lowest = Some((first, *seat_id)),
                Some((best, _)) if pusoy_rank_cmp(first, best).is_lt() => lowest = Some((first, *seat_id)),
                _ => {}
            }
        }
    }

    let (opening_card, starting_seat_id) = lowest.expect("at least one dealt card");

    Ok(PusoyDosState {
        public: PusoyDosPublicState {
            phase: "playing".into(),
            rules: *rules,
            excluded_cards,
            opening_card,
            must_include_card: Some(opening_card),
            current_seat_id: Some(starting_seat_id),
            control_seat_id: Some(starting_seat_id),
            trick: None,
            seat_card_counts,
            seat_last_actions: BTreeMap::new(),
            finished_seat_ids: Vec::new(),
            events: Vec::new(),
            standings: Vec::new(),
        },
        private: PusoyDosPrivateState { hands },
    })
}

pub fn classify_combo(cards: &[Card], rules: &PusoyDosRules) -> Result<Combo, PlayError> {
    if cards.is_empty() {
        return Err(PlayError::EmptyPlay);
    }
    ensure_no_duplicates(cards)?;

    let mut sorted = cards.to_vec();
    sort_hand(&mut sorted);

    match sorted.len() {
        1 => Ok(Combo::Single(sorted[0])),
        2 => {
            if sorted[0].rank == sorted[1].rank {
                Ok(Combo::Pair([sorted[0], sorted[1]]))
            } else {
                Err(PlayError::InvalidCombo)
            }
        }
        3 => {
            if sorted[0].rank == sorted[1].rank && sorted[1].rank == sorted[2].rank {
                Ok(Combo::Triple([sorted[0], sorted[1], sorted[2]]))
            } else {
                Err(PlayError::InvalidCombo)
            }
        }
        5 => classify_five_card([sorted[0], sorted[1], sorted[2], sorted[3], sorted[4]], rules),
        _ => Err(PlayError::InvalidCombo),
    }
}

pub fn is_bomb(combo: &Combo) -> bool {
    matches!(
        combo.five_card_category(),
        Some(FiveCardCategory::FourOfAKind | FiveCardCategory::StraightFlush | FiveCardCategory::RoyalFlush)
    )
}

fn is_bomb_on_single_two(candidate: &Combo, current: &Combo, rules: &PusoyDosRules) -> bool {
    rules.bombs_enabled && matches!(current, Combo::Single(c) if c.rank == Rank::Two) && is_bomb(candidate)
}

pub fn can_beat(candidate: &Combo, current: &Combo, rules: &PusoyDosRules) -> bool {
    if candidate.card_count() != current.card_count() {
        return is_bomb_on_single_two(candidate, current, rules);
    }

    match (candidate, current) {
        (Combo::Single(a), Combo::Single(b)) => pusoy_rank_cmp(*a, *b).is_gt(),
        (Combo::Pair(a), Combo::Pair(b)) => {
            let cmp = a[0].rank.pusoy_order().cmp(&b[0].rank.pusoy_order());
            if cmp.is_ne() {
                cmp.is_gt()
            } else {
                a[1].suit.pusoy_order() > b[1].suit.pusoy_order()
            }
        }
        (Combo::Triple(a), Combo::Triple(b)) => a[0].rank.pusoy_order() > b[0].rank.pusoy_order(),
        (Combo::FiveCard { rank_score: a, .. }, Combo::FiveCard { rank_score: b, .. }) => a > b,
        _ => false,
    }
}

pub fn apply_play(
    mut state: PusoyDosState,
    seats: &[SeatSnapshot],
    acting_seat_id: u64,
    played_cards: &[Card],
) -> Result<PlayOutcome, PlayError> {
    if state.public.phase == "completed" {
        return Err(PlayError::MatchCompleted);
    }
    if state.public.current_seat_id != Some(acting_seat_id) {
        return Err(PlayError::NotYourTurn);
    }
    if played_cards.is_empty() {
        return Err(PlayError::EmptyPlay);
    }
    ensure_no_duplicates(played_cards)?;

    let rules = state.public.rules;
    let hand = state
        .private
        .hands
        .get(&acting_seat_id)
        .ok_or(PlayError::SeatNotFound)?;
    for card in played_cards {
        if !hand.contains(card) {
            return Err(PlayError::CardNotInHand);
        }
    }

    if let Some(required) = state.public.must_include_card
        && !played_cards.contains(&required)
    {
        return Err(PlayError::MustIncludeOpeningCard(required.display_pretty()));
    }

    let combo = classify_combo(played_cards, &rules)?;

    let mut is_bomb_play = false;
    if let Some(ref trick) = state.public.trick {
        let current_combo = classify_combo(&trick.last_cards, &rules)?;
        is_bomb_play = is_bomb_on_single_two(&combo, &current_combo, &rules);
        if combo.card_count() != current_combo.card_count() && !is_bomb_play {
            return Err(PlayError::WrongCardCount {
                expected: current_combo.card_count(),
            });
        }
        if !can_beat(&combo, &current_combo, &rules) {
            return Err(PlayError::DoesNotBeatTrick);
        }
    }

    let played_set: HashSet<Card> = played_cards.iter().copied().collect();
    let updated_hand = state.private.hands.get_mut(&acting_seat_id).unwrap();
    updated_hand.retain(|c| !played_set.contains(c));
    let remaining_count = updated_hand.len();
    state.public.seat_card_counts.insert(acting_seat_id, remaining_count);
    state.public.must_include_card = None;

    let sorted_played = combo.sorted_cards();
    let combo_label = if is_bomb_play {
        format!("BOMB · {}", combo.label())
    } else {
        combo.label()
    };
    let category_code = combo.category_code().to_string();

    let (lead_seat_id, play_count) = match state.public.trick.as_ref() {
        Some(existing) => (existing.lead_seat_id, existing.play_count + 1),
        None => (acting_seat_id, 1),
    };

    state.public.trick = Some(PusoyDosTrick {
        lead_seat_id,
        last_seat_id: acting_seat_id,
        last_combo_label: combo_label.clone(),
        last_category: category_code,
        last_cards: sorted_played.clone(),
        play_count,
        consecutive_passes: 0,
        passed_seat_ids: Vec::new(),
    });
    state.public.control_seat_id = Some(acting_seat_id);
    state
        .public
        .seat_last_actions
        .insert(acting_seat_id, SeatAction::Played);
    push_event(
        &mut state.public.events,
        PusoyDosActionEvent {
            seat_id: acting_seat_id,
            action: "play".into(),
            label: combo_label,
            cards: sorted_played,
        },
    );

    if remaining_count == 0 {
        if !state.public.finished_seat_ids.contains(&acting_seat_id) {
            state.public.finished_seat_ids.push(acting_seat_id);
        }
        let remaining_playing = seats
            .iter()
            .filter(|s| is_playing(s, &state.public.finished_seat_ids))
            .count();

        if rules.end_mode == EndMode::FirstOut || remaining_playing <= 1 {
            let standings =
                compute_standings_with_finished(seats, &state.private.hands, &state.public.finished_seat_ids);
            let winner_player_id = standings.first().filter(|s| s.placement == 1).map(|s| s.player_id);
            state.public.phase = "completed".into();
            state.public.current_seat_id = None;
            state.public.standings = standings.clone();

            return Ok(PlayOutcome {
                state,
                combo,
                completed: true,
                winner_player_id,
                standings,
                trick_cleared: false,
            });
        }

        let placement = state.public.finished_seat_ids.len() as i32;
        let outcome_label = if placement == 1 { "win" } else { "loss" };
        let player_id = seats
            .iter()
            .find(|s| s.id == acting_seat_id)
            .map(|s| s.player_id)
            .ok_or(PlayError::SeatNotFound)?;
        state.public.standings.push(StandingEntry {
            seat_id: acting_seat_id,
            player_id,
            placement,
            outcome: outcome_label.into(),
            cards_remaining: 0,
            highest_card: None,
        });
        push_event(
            &mut state.public.events,
            PusoyDosActionEvent {
                seat_id: acting_seat_id,
                action: "finished".into(),
                label: format!("Finished #{placement}"),
                cards: Vec::new(),
            },
        );
        state.public.current_seat_id = next_playing_seat(seats, &state.public.finished_seat_ids, acting_seat_id);

        return Ok(PlayOutcome {
            state,
            combo,
            completed: false,
            winner_player_id: None,
            standings: Vec::new(),
            trick_cleared: false,
        });
    }

    let next_seat_id = next_playing_seat(seats, &state.public.finished_seat_ids, acting_seat_id);
    state.public.current_seat_id = next_seat_id;

    Ok(PlayOutcome {
        state,
        combo,
        completed: false,
        winner_player_id: None,
        standings: Vec::new(),
        trick_cleared: false,
    })
}

pub fn apply_pass(
    mut state: PusoyDosState,
    seats: &[SeatSnapshot],
    acting_seat_id: u64,
) -> Result<(PusoyDosState, bool), PlayError> {
    if state.public.phase == "completed" {
        return Err(PlayError::MatchCompleted);
    }
    if state.public.current_seat_id != Some(acting_seat_id) {
        return Err(PlayError::NotYourTurn);
    }
    let Some(trick) = state.public.trick.as_mut() else {
        return Err(PlayError::CannotPassWithControl);
    };
    if trick.last_seat_id == acting_seat_id {
        return Err(PlayError::CannotPassWithControl);
    }

    if !trick.passed_seat_ids.contains(&acting_seat_id) {
        trick.passed_seat_ids.push(acting_seat_id);
    }
    trick.consecutive_passes += 1;
    state
        .public
        .seat_last_actions
        .insert(acting_seat_id, SeatAction::Passed);
    push_event(
        &mut state.public.events,
        PusoyDosActionEvent {
            seat_id: acting_seat_id,
            action: "pass".into(),
            label: "Passed".into(),
            cards: Vec::new(),
        },
    );

    let last_seat_id = trick.last_seat_id;
    let passed_set: HashSet<u64> = trick.passed_seat_ids.iter().copied().collect();
    let all_others_passed = seats
        .iter()
        .filter(|s| is_playing(s, &state.public.finished_seat_ids) && s.id != last_seat_id)
        .all(|s| passed_set.contains(&s.id));

    if all_others_passed {
        clear_trick(&mut state, seats, last_seat_id);
        return Ok((state, true));
    }

    state.public.current_seat_id = next_playing_seat(seats, &state.public.finished_seat_ids, acting_seat_id);
    Ok((state, false))
}

pub fn apply_skip(mut state: PusoyDosState, seats: &[SeatSnapshot], target_seat_id: u64) -> (PusoyDosState, bool) {
    if state.public.phase == "completed" || state.public.finished_seat_ids.contains(&target_seat_id) {
        return (state, false);
    }

    state
        .public
        .seat_last_actions
        .insert(target_seat_id, SeatAction::Skipped);
    push_event(
        &mut state.public.events,
        PusoyDosActionEvent {
            seat_id: target_seat_id,
            action: "skip".into(),
            label: "Skipped by Host".into(),
            cards: Vec::new(),
        },
    );

    if let Some(trick) = state.public.trick.as_mut() {
        let last_seat_id = trick.last_seat_id;
        if target_seat_id != last_seat_id {
            if !trick.passed_seat_ids.contains(&target_seat_id) {
                trick.passed_seat_ids.push(target_seat_id);
            }
            trick.consecutive_passes += 1;
            let passed_set: HashSet<u64> = trick.passed_seat_ids.iter().copied().collect();
            let all_others_passed = seats
                .iter()
                .filter(|s| is_playing(s, &state.public.finished_seat_ids) && s.id != last_seat_id)
                .all(|s| passed_set.contains(&s.id));
            if all_others_passed {
                clear_trick(&mut state, seats, last_seat_id);
                return (state, true);
            }
        }
    } else if state.public.current_seat_id == Some(target_seat_id) {
        // Skipping a Seat holding free Control advances Control cleanly and clears the opening-card lock
        // so the next Seat is not deadlocked holding a card they don't own.
        state.public.must_include_card = None;
        let next = next_playing_seat(seats, &state.public.finished_seat_ids, target_seat_id);
        state.public.control_seat_id = next;
        state.public.current_seat_id = next;
        return (state, false);
    }

    if state.public.current_seat_id == Some(target_seat_id) {
        state.public.current_seat_id = next_playing_seat(seats, &state.public.finished_seat_ids, target_seat_id);
    }
    (state, false)
}

pub struct ForfeitOutcome {
    pub state: PusoyDosState,
    pub completed: bool,
    pub winner_player_id: Option<u64>,
    pub standings: Vec<StandingEntry>,
    pub trick_cleared: bool,
}

/// Applies a Seat forfeit after the caller has updated `seats` with the target Seat marked `Forfeited`.
pub fn apply_forfeit(mut state: PusoyDosState, seats: &[SeatSnapshot], forfeited_seat_id: u64) -> ForfeitOutcome {
    if state.public.phase == "completed" || state.public.finished_seat_ids.contains(&forfeited_seat_id) {
        return ForfeitOutcome {
            state,
            completed: false,
            winner_player_id: None,
            standings: Vec::new(),
            trick_cleared: false,
        };
    }

    state
        .public
        .seat_last_actions
        .insert(forfeited_seat_id, SeatAction::Forfeited);
    push_event(
        &mut state.public.events,
        PusoyDosActionEvent {
            seat_id: forfeited_seat_id,
            action: "forfeit".into(),
            label: "Forfeited".into(),
            cards: Vec::new(),
        },
    );

    if state.public.current_seat_id == Some(forfeited_seat_id) {
        state.public.must_include_card = None;
    }

    let playing_seats: Vec<&SeatSnapshot> = seats
        .iter()
        .filter(|s| is_playing(s, &state.public.finished_seat_ids))
        .collect();
    if playing_seats.len() <= 1 {
        let standings = if state.public.finished_seat_ids.is_empty() {
            let winner_seat_id = playing_seats.first().map(|s| s.id).unwrap_or(forfeited_seat_id);
            compute_standings(seats, &state.private.hands, winner_seat_id)
        } else {
            compute_standings_with_finished(seats, &state.private.hands, &state.public.finished_seat_ids)
        };
        let winner_player_id = standings.first().filter(|s| s.placement == 1).map(|s| s.player_id);
        state.public.phase = "completed".into();
        state.public.current_seat_id = None;
        state.public.standings = standings.clone();
        return ForfeitOutcome {
            state,
            completed: true,
            winner_player_id,
            standings,
            trick_cleared: false,
        };
    }

    let mut trick_cleared = false;
    if let Some(trick) = state.public.trick.as_ref() {
        let last_seat_id = trick.last_seat_id;
        let passed_set: HashSet<u64> = trick.passed_seat_ids.iter().copied().collect();
        let all_others_passed = playing_seats
            .iter()
            .filter(|s| s.id != last_seat_id)
            .all(|s| passed_set.contains(&s.id));
        if all_others_passed {
            clear_trick(&mut state, seats, last_seat_id);
            trick_cleared = true;
        }
    }

    if !trick_cleared && state.public.current_seat_id == Some(forfeited_seat_id) {
        let next = next_playing_seat(seats, &state.public.finished_seat_ids, forfeited_seat_id);
        state.public.current_seat_id = next;
        if state.public.trick.is_none() {
            state.public.control_seat_id = next;
        }
    }

    ForfeitOutcome {
        state,
        completed: false,
        winner_player_id: None,
        standings: Vec::new(),
        trick_cleared,
    }
}

pub fn compute_standings(
    seats: &[SeatSnapshot],
    hands: &BTreeMap<u64, Vec<Card>>,
    winner_seat_id: u64,
) -> Vec<StandingEntry> {
    compute_standings_with_finished(seats, hands, &[winner_seat_id])
}

pub fn compute_standings_with_finished(
    seats: &[SeatSnapshot],
    hands: &BTreeMap<u64, Vec<Card>>,
    finished_seat_ids: &[u64],
) -> Vec<StandingEntry> {
    struct StandingCandidate<'a> {
        finished_pos: Option<usize>,
        is_forfeited: bool,
        remaining: usize,
        highest: Option<Card>,
        seat: &'a SeatSnapshot,
    }

    let mut entries: Vec<StandingCandidate<'_>> = seats
        .iter()
        .map(|seat| {
            let finished_pos = finished_seat_ids.iter().position(|&id| id == seat.id);
            let is_forfeited = seat.status == SeatStatus::Forfeited;
            let hand = hands.get(&seat.id).map(Vec::as_slice).unwrap_or(&[]);
            let highest = hand.iter().copied().max_by(|a, b| pusoy_rank_cmp(*a, *b));
            StandingCandidate {
                finished_pos,
                is_forfeited,
                remaining: hand.len(),
                highest,
                seat,
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        let group_a = match a.finished_pos {
            Some(pos) => (0u8, pos),
            None if !a.is_forfeited => (1u8, 0),
            None => (2u8, 0),
        };
        let group_b = match b.finished_pos {
            Some(pos) => (0u8, pos),
            None if !b.is_forfeited => (1u8, 0),
            None => (2u8, 0),
        };
        group_a
            .cmp(&group_b)
            .then_with(|| a.remaining.cmp(&b.remaining))
            .then_with(|| match (a.highest, b.highest) {
                (Some(ca), Some(cb)) => pusoy_rank_cmp(ca, cb),
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            })
            .then_with(|| a.seat.id.cmp(&b.seat.id))
    });

    entries
        .into_iter()
        .enumerate()
        .map(|(idx, candidate)| {
            let placement = (idx + 1) as i32;
            let outcome = if candidate.finished_pos == Some(0) || (placement == 1 && !candidate.is_forfeited) {
                "win"
            } else if candidate.is_forfeited && candidate.finished_pos.is_none() {
                "forfeited"
            } else {
                "loss"
            };
            StandingEntry {
                seat_id: candidate.seat.id,
                player_id: candidate.seat.player_id,
                placement,
                outcome: outcome.into(),
                cards_remaining: candidate.remaining,
                highest_card: candidate.highest,
            }
        })
        .collect()
}

fn is_playing(seat: &SeatSnapshot, finished_seat_ids: &[u64]) -> bool {
    seat.status == SeatStatus::Active && !finished_seat_ids.contains(&seat.id)
}

fn clear_trick(state: &mut PusoyDosState, seats: &[SeatSnapshot], preferred_seat_id: u64) {
    let next_control = if seats
        .iter()
        .any(|s| s.id == preferred_seat_id && is_playing(s, &state.public.finished_seat_ids))
    {
        Some(preferred_seat_id)
    } else {
        next_playing_seat(seats, &state.public.finished_seat_ids, preferred_seat_id)
    };
    state.public.trick = None;
    state.public.seat_last_actions.clear();
    state.public.control_seat_id = next_control;
    state.public.current_seat_id = next_control;
    push_event(
        &mut state.public.events,
        PusoyDosActionEvent {
            seat_id: next_control.unwrap_or(preferred_seat_id),
            action: "trick_cleared".into(),
            label: "Trick cleared — new Control".into(),
            cards: Vec::new(),
        },
    );
}

fn next_playing_seat(seats: &[SeatSnapshot], finished_seat_ids: &[u64], current_seat_id: u64) -> Option<u64> {
    let start_idx = seats.iter().position(|s| s.id == current_seat_id)?;
    for offset in 1..=seats.len() {
        let candidate = &seats[(start_idx + offset) % seats.len()];
        if is_playing(candidate, finished_seat_ids) && candidate.id != current_seat_id {
            return Some(candidate.id);
        }
    }
    None
}

fn push_event(events: &mut Vec<PusoyDosActionEvent>, event: PusoyDosActionEvent) {
    events.push(event);
    if events.len() > 20 {
        let excess = events.len() - 20;
        events.drain(0..excess);
    }
}

fn ensure_no_duplicates(cards: &[Card]) -> Result<(), PlayError> {
    let mut seen = HashSet::with_capacity(cards.len());
    for card in cards {
        if !seen.insert(*card) {
            return Err(PlayError::DuplicateCards);
        }
    }
    Ok(())
}

fn highest_card(cards: &[Card; 5]) -> Card {
    *cards
        .iter()
        .max_by(|a, b| pusoy_rank_cmp(**a, **b))
        .expect("five cards")
}

fn classify_five_card(cards: [Card; 5], rules: &PusoyDosRules) -> Result<Combo, PlayError> {
    let is_flush = cards.iter().all(|c| c.suit == cards[0].suit);
    let straight_info = detect_straight(&cards, rules.straight_order);

    let mut counts: BTreeMap<u8, (usize, Rank)> = BTreeMap::new();
    for card in cards {
        counts
            .entry(card.rank.pusoy_order())
            .and_modify(|(n, _)| *n += 1)
            .or_insert((1, card.rank));
    }

    let mut freq: Vec<(usize, u8)> = counts.iter().map(|(&order, &(n, _))| (n, order)).collect();
    freq.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    if let Some((strength, top_suit_order, is_royal)) = straight_info {
        if is_flush {
            let (category, score) = if is_royal {
                (
                    FiveCardCategory::RoyalFlush,
                    FiveCardCategory::RoyalFlush.base_score() + i64::from(top_suit_order),
                )
            } else {
                (
                    FiveCardCategory::StraightFlush,
                    FiveCardCategory::StraightFlush.base_score() + i64::from(strength) * 16 + i64::from(top_suit_order),
                )
            };
            return Ok(Combo::FiveCard {
                category,
                cards,
                rank_score: score,
            });
        }
        return Ok(Combo::FiveCard {
            category: FiveCardCategory::Straight,
            cards,
            rank_score: FiveCardCategory::Straight.base_score() + i64::from(strength) * 16 + i64::from(top_suit_order),
        });
    }

    if is_flush {
        let mut desc = cards.to_vec();
        desc.sort_by(|a, b| pusoy_rank_cmp(*b, *a));
        let mut ranks_packed: i64 = 0;
        for card in &desc {
            ranks_packed = ranks_packed * 16 + i64::from(card.rank.pusoy_order());
        }
        let top_suit = i64::from(desc[0].suit.pusoy_order());
        let score = match rules.flush_tiebreak {
            FlushTiebreak::RankFirst => FiveCardCategory::Flush.base_score() + ranks_packed * 16 + top_suit,
            FlushTiebreak::SuitFirst => FiveCardCategory::Flush.base_score() + top_suit * 2_000_000 + ranks_packed,
        };
        return Ok(Combo::FiveCard {
            category: FiveCardCategory::Flush,
            cards,
            rank_score: score,
        });
    }

    if freq.len() == 2 && freq[0].0 == 4 {
        let quad_rank = i64::from(freq[0].1);
        return Ok(Combo::FiveCard {
            category: FiveCardCategory::FourOfAKind,
            cards,
            rank_score: FiveCardCategory::FourOfAKind.base_score() + quad_rank,
        });
    }

    if freq.len() == 2 && freq[0].0 == 3 && freq[1].0 == 2 {
        let triple_rank = i64::from(freq[0].1);
        return Ok(Combo::FiveCard {
            category: FiveCardCategory::FullHouse,
            cards,
            rank_score: FiveCardCategory::FullHouse.base_score() + triple_rank,
        });
    }

    Err(PlayError::InvalidCombo)
}

/// Returns `(straight_strength, top_card_suit_order, is_royal_broadway)` for valid 5-card straights.
fn detect_straight(cards: &[Card; 5], order: StraightOrder) -> Option<(u8, u8, bool)> {
    let mut unique_faces: Vec<u8> = cards.iter().map(|c| c.rank.face_value()).collect();
    unique_faces.sort_unstable();
    unique_faces.dedup();
    if unique_faces.len() != 5 {
        return None;
    }

    let suit_for_face = |face: u8| -> u8 {
        cards
            .iter()
            .find(|c| c.rank.face_value() == face)
            .map(|c| c.suit.pusoy_order())
            .unwrap_or(0)
    };

    // Valid sequences by face values (A=1, 2=2, ..., 10=10, J=11, Q=12, K=13)
    // A-2-3-4-5, 2-3-4-5-6, ..., 9-10-J-Q-K, and broadway 10-J-Q-K-A ([1, 10, 11, 12, 13]).
    let (seq_kind, top_face) = if unique_faces == [1, 10, 11, 12, 13] {
        (10u8, 1u8)
    } else if unique_faces.windows(2).all(|w| w[1] == w[0] + 1) {
        let low = unique_faces[0];
        let high = unique_faces[4];
        (low, high)
    } else {
        return None;
    };

    // Only treat suited 10-J-Q-K-A as Royal Flush when Ace-high straights are active;
    // under AceLow, suited 2-3-4-5-6 is the highest straight flush.
    let is_royal = order == StraightOrder::AceHigh && seq_kind == 10;

    let strength = match order {
        StraightOrder::AceHigh => {
            // A-2-3-4-5 (low=1) -> 1, 2-3-4-5-6 (low=2) -> 2, ..., 9-10-J-Q-K (low=9) -> 9, 10-J-Q-K-A -> 10
            seq_kind
        }
        StraightOrder::AceLow => {
            // 3-4-5-6-7 (low=3) -> 1, ..., 10-J-Q-K-A -> 8, A-2-3-4-5 (low=1) -> 9, 2-3-4-5-6 (low=2) -> 10
            match seq_kind {
                1 => 9,
                2 => 10,
                10 => 8,
                other => other.saturating_sub(2),
            }
        }
    };

    Some((strength, suit_for_face(top_face), is_royal))
}
