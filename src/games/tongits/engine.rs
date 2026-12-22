use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::games::cards::{Card, SeatSnapshot};
use crate::models::{SeatOutcome, SeatStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeldKind {
    Set,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TongitsPhase {
    Playing,
    Fighting,
    HandOver,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FightResponse {
    Pending,
    Challenge,
    Fold,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsFightState {
    pub caller_seat_id: u64,
    pub caller_player_id: u64,
    pub responses: BTreeMap<u64, FightResponse>,
    #[serde(default)]
    pub response_order: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsHandHistoryEntry {
    pub hand_number: u32,
    pub winner_seat_id: u64,
    pub winner_player_id: u64,
    pub win_method: String,
    #[serde(default)]
    pub win_reason: Option<String>,
    pub turn_count: u32,
    #[serde(default)]
    pub burned_seat_ids: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnPhase {
    Draw,
    Play,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposedMeld {
    pub id: String,
    pub owner_seat_id: u64,
    pub kind: MeldKind,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretMeld {
    pub kind: MeldKind,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretMeldEvaluation {
    pub secret_melds: Vec<SecretMeld>,
    pub deadwood_cards: Vec<Card>,
    pub deadwood: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsSeatPublic {
    pub seat_id: u64,
    pub player_id: u64,
    pub status: SeatStatus,
    pub hand_count: usize,
    pub fight_blocked: bool,
    pub turns_taken: u32,
    pub exposed_meld_count: usize,
    pub is_dealer: bool,
    pub is_burned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsActionRecord {
    pub seat_id: u64,
    pub action: String,
    pub label: String,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsStandingEntry {
    pub seat_id: u64,
    pub player_id: u64,
    pub placement: i32,
    pub outcome: SeatOutcome,
    pub hand_count: usize,
    pub deadwood: u32,
    pub is_burned: bool,
    #[serde(default)]
    pub secret_melds: Vec<SecretMeld>,
    #[serde(default)]
    pub deadwood_cards: Vec<Card>,
    #[serde(default)]
    pub revealed: bool,
    #[serde(default)]
    pub fight_role: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TongitsPublicState {
    pub phase: TongitsPhase,
    pub dealer_seat_id: u64,
    pub current_seat_id: Option<u64>,
    pub turn_phase: TurnPhase,
    pub stock_count: usize,
    pub discard_pile_top: Option<Card>,
    pub discard_pile_count: usize,
    pub discard_history: Vec<Card>,
    pub exposed_melds: Vec<ExposedMeld>,
    pub seats: Vec<TongitsSeatPublic>,
    pub last_stock_drawer_seat_id: Option<u64>,
    pub last_action: Option<TongitsActionRecord>,
    pub events: Vec<TongitsActionRecord>,
    pub winner_seat_id: Option<u64>,
    pub winner_player_id: Option<u64>,
    pub win_method: Option<String>,
    #[serde(default)]
    pub win_reason: Option<String>,
    pub turn_count: u32,
    pub jackpot_mode: bool,
    #[serde(default = "default_hand_number")]
    pub hand_number: u32,
    #[serde(default)]
    pub streak_player_id: Option<u64>,
    #[serde(default)]
    pub streak_seat_id: Option<u64>,
    #[serde(default)]
    pub streak_count: u32,
    #[serde(default)]
    pub hand_history: Vec<TongitsHandHistoryEntry>,
    #[serde(default)]
    pub last_hand_burned_seat_ids: Vec<u64>,
    #[serde(default)]
    pub fight: Option<TongitsFightState>,
    pub standings: Vec<TongitsStandingEntry>,
}

fn default_hand_number() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TongitsPrivateState {
    pub hands: BTreeMap<u64, Vec<Card>>,
    /// Remaining face-down Stock cards; the last element is popped first on draw.
    pub stock: Vec<Card>,
    /// Cards contributed by each exposed Meld's owner (excludes opponent Sapaw cards), keyed by meld id.
    #[serde(default)]
    pub meld_owner_cards: BTreeMap<String, Vec<Card>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TongitsState {
    pub public: TongitsPublicState,
    pub private: TongitsPrivateState,
}

impl TongitsState {
    pub fn meld_owner_cards(&self, meld_id: &str) -> &[Card] {
        if let Some(cards) = self.private.meld_owner_cards.get(meld_id) {
            return cards.as_slice();
        }
        self.public
            .exposed_melds
            .iter()
            .find(|m| m.id == meld_id)
            .map(|m| m.cards.as_slice())
            .unwrap_or(&[])
    }

    pub fn project_for(&self, viewer_seat_id: Option<u64>) -> (TongitsPublicState, Option<Vec<Card>>) {
        let hand = viewer_seat_id.and_then(|sid| {
            let mut cards = self.private.hands.get(&sid)?.clone();
            sort_tongits_hand(&mut cards);
            Some(cards)
        });
        (self.public.clone(), hand)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedHandSeatStat {
    pub seat_id: u64,
    pub player_id: u64,
    pub is_winner: bool,
    pub win_method: Option<String>,
    pub is_burned: bool,
    pub deadwood: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedHandMeldStat {
    pub player_id: u64,
    pub kind: MeldKind,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedHandStats {
    pub hand_number: u32,
    pub turn_count: u32,
    pub seat_results: Vec<CompletedHandSeatStat>,
    pub exposed_melds: Vec<CompletedHandMeldStat>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TongitsTransition {
    pub state: TongitsState,
    pub completed_hand: Option<CompletedHandStats>,
}

impl TongitsTransition {
    fn unchanged(state: TongitsState) -> Self {
        Self {
            state,
            completed_hand: None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TongitsError {
    #[error("This match is already completed.")]
    MatchCompleted,
    #[error("It is not your turn.")]
    NotYourTurn,
    #[error("Invalid player count for Tongits (expected 2 or 3).")]
    InvalidPlayerCount,
    #[error("Dealer seat is not part of this match.")]
    InvalidDealer,
    #[error("Invalid deck size (expected 52 cards).")]
    InvalidDeckSize,
    #[error("You must draw from the Stock or pick up the Discard Pile first.")]
    MustDrawFirst,
    #[error("You already drew for this turn.")]
    AlreadyDrew,
    #[error("The Stock is empty.")]
    StockEmpty,
    #[error("The Discard Pile is empty.")]
    DiscardPileEmpty,
    #[error("Picking up the Discard Pile requires at least 2 cards from your hand to form a new Meld.")]
    PickupRequiresNewMeld,
    #[error("Selected cards do not form a valid Meld (3-4 same rank or 3+ consecutive same suit, Ace low only).")]
    InvalidMeld,
    #[error("Selected cards do not extend that Meld.")]
    InvalidSapaw,
    #[error("You must select at least one card.")]
    EmptySelection,
    #[error("Duplicate cards are not allowed.")]
    DuplicateCards,
    #[error("One or more selected cards are not in your hand.")]
    CardsNotInHand,
    #[error("That exposed Meld was not found.")]
    MeldNotFound,
    #[error("You must expose at least one Meld before calling Fight (Secret Melds do not count).")]
    FightRequiresExposedMeld,
    #[error("You cannot call Fight because another Player Sapaw-ed your Meld since your last turn.")]
    FightBlockedBySapaw,
    #[error("No Fight is currently active.")]
    NoActiveFight,
    #[error("You are not a responder in this Fight.")]
    NotFightResponder,
    #[error("You already responded to this Fight.")]
    AlreadyResponded,
    #[error("Invalid Fight response.")]
    InvalidFightResponse,
    #[error("The next hand can only be dealt between hands in Hit/Jackpot mode.")]
    NotHandOver,
}

/// Deadwood scoring value: Ace = 1, 2–10 = face value, J/Q/K = 10.
pub fn deadwood_value(card: Card) -> u32 {
    match card.rank.face_value() {
        v @ 1..=10 => u32::from(v),
        _ => 10,
    }
}

pub fn hand_deadwood(cards: &[Card]) -> u32 {
    cards.iter().copied().map(deadwood_value).sum()
}

pub fn sort_tongits_hand(cards: &mut [Card]) {
    cards.sort_by_key(|c| (c.rank.face_value(), c.suit.pusoy_order()));
}

/// Computes the exact optimal partition of unexposed hand cards into disjoint valid Secret Melds
/// (Sets of 3–4 same rank, Runs of 3+ consecutive same-suit Ace-low) minimizing total Deadwood.
///
/// Uses memoized backtracking over a bitmask (supports up to 16 cards; Tongits hands hold <= 13).
pub fn evaluate_secret_melds(cards: &[Card]) -> SecretMeldEvaluation {
    let mut sorted = cards.to_vec();
    sort_tongits_hand(&mut sorted);
    let n = sorted.len();
    if !(3..=16).contains(&n) {
        let deadwood = hand_deadwood(&sorted);
        return SecretMeldEvaluation {
            secret_melds: Vec::new(),
            deadwood_cards: sorted,
            deadwood,
        };
    }

    let values: Vec<u32> = sorted.iter().copied().map(deadwood_value).collect();
    let total_dw: u32 = values.iter().sum();

    struct CandidateMeld {
        mask: u16,
        kind: MeldKind,
        saved: u32,
        len: u32,
    }

    let mut candidates: Vec<CandidateMeld> = Vec::new();

    // Enumerate all valid Sets of size 3 and 4.
    let mut by_rank: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (idx, card) in sorted.iter().enumerate() {
        by_rank.entry(card.rank.face_value()).or_default().push(idx);
    }
    for indices in by_rank.values() {
        let mut unique_by_suit: Vec<(u8, usize)> = Vec::new();
        for &idx in indices {
            let suit_ord = sorted[idx].suit.pusoy_order();
            if !unique_by_suit.iter().any(|(s, _)| *s == suit_ord) {
                unique_by_suit.push((suit_ord, idx));
            }
        }
        let k = unique_by_suit.len();
        if k >= 3 {
            for a in 0..k {
                for b in (a + 1)..k {
                    for c in (b + 1)..k {
                        let ia = unique_by_suit[a].1;
                        let ib = unique_by_suit[b].1;
                        let ic = unique_by_suit[c].1;
                        let mask = (1u16 << ia) | (1u16 << ib) | (1u16 << ic);
                        let saved = values[ia] + values[ib] + values[ic];
                        candidates.push(CandidateMeld {
                            mask,
                            kind: MeldKind::Set,
                            saved,
                            len: 3,
                        });
                    }
                }
            }
        }
        if k == 4 {
            let mut mask = 0u16;
            let mut saved = 0u32;
            for &(_, idx) in &unique_by_suit {
                mask |= 1u16 << idx;
                saved += values[idx];
            }
            candidates.push(CandidateMeld {
                mask,
                kind: MeldKind::Set,
                saved,
                len: 4,
            });
        }
    }

    // Enumerate all valid Ace-low Runs of length >= 3.
    let mut by_suit: BTreeMap<u8, Vec<(u8, usize)>> = BTreeMap::new();
    for (idx, card) in sorted.iter().enumerate() {
        let suit_ord = card.suit.pusoy_order();
        let face = card.rank.face_value();
        let entry = by_suit.entry(suit_ord).or_default();
        if !entry.iter().any(|(f, _)| *f == face) {
            entry.push((face, idx));
        }
    }
    for suit_cards in by_suit.values_mut() {
        suit_cards.sort_by_key(|(f, _)| *f);
        let len = suit_cards.len();
        for start in 0..len {
            let mut mask = 1u16 << suit_cards[start].1;
            let mut saved = values[suit_cards[start].1];
            let mut count = 1u32;
            for end in (start + 1)..len {
                if suit_cards[end].0 != suit_cards[end - 1].0 + 1 {
                    break;
                }
                mask |= 1u16 << suit_cards[end].1;
                saved += values[suit_cards[end].1];
                count += 1;
                if count >= 3 {
                    candidates.push(CandidateMeld {
                        mask,
                        kind: MeldKind::Run,
                        saved,
                        len: count,
                    });
                }
            }
        }
    }

    // Index candidate melds by their lowest set bit for canonical memoization.
    let mut by_lsb: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (cid, cand) in candidates.iter().enumerate() {
        let lsb = cand.mask.trailing_zeros() as usize;
        by_lsb[lsb].push(cid);
    }

    let full_mask: u16 = (1u16 << n) - 1;
    type MemoEntry = ((u32, u32), Option<usize>);
    let mut memo: Vec<Option<MemoEntry>> = vec![None; (full_mask as usize) + 1];

    fn solve(
        mask: u16,
        candidates: &[CandidateMeld],
        by_lsb: &[Vec<usize>],
        memo: &mut [Option<MemoEntry>],
    ) -> (u32, u32) {
        if mask == 0 {
            return (0, 0);
        }
        if let Some((best, _)) = memo[mask as usize] {
            return best;
        }
        let lsb = mask.trailing_zeros() as usize;
        // Option 1: leave lowest card unmelded.
        let mut best_score = solve(mask & !(1u16 << lsb), candidates, by_lsb, memo);
        let mut best_choice: Option<usize> = None;

        // Option 2: include lowest card in one of its candidate melds.
        for &cid in &by_lsb[lsb] {
            let cand = &candidates[cid];
            if (cand.mask & mask) == cand.mask {
                let (sub_saved, sub_len) = solve(mask & !cand.mask, candidates, by_lsb, memo);
                let score = (cand.saved + sub_saved, cand.len + sub_len);
                if score > best_score {
                    best_score = score;
                    best_choice = Some(cid);
                }
            }
        }

        memo[mask as usize] = Some((best_score, best_choice));
        best_score
    }

    let (saved_dw, _) = solve(full_mask, &candidates, &by_lsb, &mut memo);

    let mut secret_melds = Vec::new();
    let mut used_mask = 0u16;
    let mut cursor = full_mask;
    while cursor != 0 {
        let Some((_, choice)) = memo[cursor as usize] else {
            break;
        };
        let lsb = cursor.trailing_zeros() as usize;
        match choice {
            Some(cid) => {
                let cand = &candidates[cid];
                let mut meld_cards = Vec::with_capacity(cand.len as usize);
                for (i, &card) in sorted.iter().enumerate().take(n) {
                    if (cand.mask & (1u16 << i)) != 0 {
                        meld_cards.push(card);
                    }
                }
                secret_melds.push(SecretMeld {
                    kind: cand.kind,
                    cards: meld_cards,
                });
                used_mask |= cand.mask;
                cursor &= !cand.mask;
            }
            None => {
                cursor &= !(1u16 << lsb);
            }
        }
    }

    let deadwood_cards: Vec<Card> = sorted
        .into_iter()
        .enumerate()
        .filter(|(i, _)| (used_mask & (1u16 << i)) == 0)
        .map(|(_, c)| c)
        .collect();

    SecretMeldEvaluation {
        secret_melds,
        deadwood_cards,
        deadwood: total_dw - saved_dw,
    }
}

/// Validates a Tongits Meld:
/// - Set: 3 or 4 cards of the same rank, all distinct suits.
/// - Run: 3+ consecutive cards of the same suit with Ace low only (`A-2-3` valid, `Q-K-A` invalid).
pub fn validate_meld(cards: &[Card]) -> Result<MeldKind, TongitsError> {
    if cards.len() < 3 {
        return Err(TongitsError::InvalidMeld);
    }
    ensure_unique(cards)?;

    let first_rank = cards[0].rank;
    if cards.len() <= 4 && cards.iter().all(|c| c.rank == first_rank) {
        let suits: HashSet<_> = cards.iter().map(|c| c.suit).collect();
        if suits.len() == cards.len() {
            return Ok(MeldKind::Set);
        }
        return Err(TongitsError::InvalidMeld);
    }

    let first_suit = cards[0].suit;
    if cards.iter().all(|c| c.suit == first_suit) {
        let mut values: Vec<u8> = cards.iter().map(|c| c.rank.face_value()).collect();
        values.sort_unstable();
        let is_consecutive = values.windows(2).all(|w| w[1] == w[0] + 1);
        if is_consecutive {
            return Ok(MeldKind::Run);
        }
    }

    Err(TongitsError::InvalidMeld)
}

/// Validates Sapaw cards onto an existing exposed Meld and returns the sorted combined cards.
pub fn validate_sapaw(existing: &ExposedMeld, added: &[Card]) -> Result<Vec<Card>, TongitsError> {
    if added.is_empty() {
        return Err(TongitsError::EmptySelection);
    }
    ensure_unique(added)?;

    let mut combined = existing.cards.clone();
    combined.extend_from_slice(added);
    let kind = validate_meld(&combined).map_err(|_| TongitsError::InvalidSapaw)?;
    if kind != existing.kind {
        return Err(TongitsError::InvalidSapaw);
    }
    sort_tongits_hand(&mut combined);
    Ok(combined)
}

/// Chooses up to `max_players` active Players for a Tongits Match and returns `(selected_player_ids, dealer_idx)`.
///
/// When the Room has 4+ members, the previous Tongits winner (if still in the Room) stays seated
/// as Dealer, waiting Spectators rotate in ahead of recently seated Players, and the rest stay
/// Spectators until the next Match.
pub fn select_tongits_players(
    member_ids: &[u64],
    last_seated_ids: Option<&[u64]>,
    last_winner_id: Option<u64>,
    max_players: usize,
) -> (Vec<u64>, usize) {
    if member_ids.len() <= max_players {
        let dealer_idx = last_winner_id
            .and_then(|wid| member_ids.iter().position(|&id| id == wid))
            .unwrap_or(0);
        return (member_ids.to_vec(), dealer_idx);
    }

    let previous_seated: HashSet<u64> = last_seated_ids.unwrap_or(&[]).iter().copied().collect();
    let mut ordered = Vec::with_capacity(member_ids.len());

    if let Some(winner_id) = last_winner_id
        && member_ids.contains(&winner_id)
    {
        ordered.push(winner_id);
    }
    for &id in member_ids {
        if !ordered.contains(&id) && !previous_seated.contains(&id) {
            ordered.push(id);
        }
    }
    for &id in member_ids {
        if !ordered.contains(&id) {
            ordered.push(id);
        }
    }

    ordered.truncate(max_players);
    let dealer_idx = last_winner_id
        .and_then(|wid| ordered.iter().position(|&id| id == wid))
        .unwrap_or(0);
    (ordered, dealer_idx)
}

pub fn deal_tongits(
    seats: &[SeatSnapshot],
    dealer_seat_id: u64,
    deck: Vec<Card>,
    jackpot_mode: bool,
) -> Result<TongitsState, TongitsError> {
    if seats.len() < 2 || seats.len() > 3 {
        return Err(TongitsError::InvalidPlayerCount);
    }
    if deck.len() != 52 {
        return Err(TongitsError::InvalidDeckSize);
    }
    let dealer_idx = seats
        .iter()
        .position(|s| s.id == dealer_seat_id)
        .ok_or(TongitsError::InvalidDealer)?;

    let mut hands_by_idx: Vec<Vec<Card>> = (0..seats.len()).map(|_| Vec::with_capacity(13)).collect();
    let mut iter = deck.into_iter();
    for _ in 0..12 {
        for offset in 0..seats.len() {
            let idx = (dealer_idx + offset) % seats.len();
            if let Some(card) = iter.next() {
                hands_by_idx[idx].push(card);
            }
        }
    }
    if let Some(extra) = iter.next() {
        hands_by_idx[dealer_idx].push(extra);
    }

    let mut stock: Vec<Card> = iter.collect();
    // Reverse so `.pop()` draws the first remaining card from the shuffled deck.
    stock.reverse();

    let mut hands = BTreeMap::new();
    let mut public_seats = Vec::with_capacity(seats.len());
    for (idx, seat) in seats.iter().enumerate() {
        let mut hand = hands_by_idx[idx].clone();
        sort_tongits_hand(&mut hand);
        public_seats.push(TongitsSeatPublic {
            seat_id: seat.id,
            player_id: seat.player_id,
            status: seat.status,
            hand_count: hand.len(),
            fight_blocked: false,
            turns_taken: 0,
            exposed_meld_count: 0,
            is_dealer: seat.id == dealer_seat_id,
            is_burned: false,
        });
        hands.insert(seat.id, hand);
    }

    let stock_count = stock.len();
    let deal_event = TongitsActionRecord {
        seat_id: dealer_seat_id,
        action: "deal".into(),
        label: format!("Dealt {} cards ({} in Stock)", seats.len(), stock_count),
        cards: Vec::new(),
    };

    Ok(TongitsState {
        public: TongitsPublicState {
            phase: TongitsPhase::Playing,
            dealer_seat_id,
            current_seat_id: Some(dealer_seat_id),
            turn_phase: TurnPhase::Play,
            stock_count,
            discard_pile_top: None,
            discard_pile_count: 0,
            discard_history: Vec::new(),
            exposed_melds: Vec::new(),
            seats: public_seats,
            last_stock_drawer_seat_id: None,
            last_action: Some(deal_event.clone()),
            events: vec![deal_event],
            winner_seat_id: None,
            winner_player_id: None,
            win_method: None,
            win_reason: None,
            turn_count: 0,
            jackpot_mode,
            hand_number: 1,
            streak_player_id: None,
            streak_seat_id: None,
            streak_count: 0,
            hand_history: Vec::new(),
            last_hand_burned_seat_ids: Vec::new(),
            fight: None,
            standings: Vec::new(),
        },
        private: TongitsPrivateState {
            hands,
            stock,
            meld_owner_cards: BTreeMap::new(),
        },
    })
}

/// Deals the next hand in a Hit/Jackpot Match, preserving streak and hand history.
pub fn deal_next_hand(state: TongitsState, deck: Vec<Card>) -> Result<TongitsTransition, TongitsError> {
    if state.public.phase != TongitsPhase::HandOver {
        return Err(TongitsError::NotHandOver);
    }
    let active_seats: Vec<SeatSnapshot> = state
        .public
        .seats
        .iter()
        .filter(|s| s.status == SeatStatus::Active)
        .map(|s| SeatSnapshot {
            id: s.seat_id,
            player_id: s.player_id,
            status: s.status,
        })
        .collect();
    let dealer_seat_id = state
        .public
        .winner_seat_id
        .filter(|wid| active_seats.iter().any(|s| s.id == *wid))
        .or_else(|| active_seats.first().map(|s| s.id))
        .ok_or(TongitsError::InvalidDealer)?;

    let mut next = deal_tongits(&active_seats, dealer_seat_id, deck, state.public.jackpot_mode)?;
    next.public.hand_number = state.public.hand_number + 1;
    next.public.streak_player_id = state.public.streak_player_id;
    next.public.streak_seat_id = state.public.streak_seat_id;
    next.public.streak_count = state.public.streak_count;
    next.public.hand_history = state.public.hand_history;
    let hand_number = next.public.hand_number;
    push_event(
        &mut next,
        TongitsActionRecord {
            seat_id: dealer_seat_id,
            action: "next_hand".into(),
            label: format!("Dealt Hand #{hand_number}"),
            cards: Vec::new(),
        },
    );
    Ok(TongitsTransition::unchanged(next))
}

pub fn apply_draw_stock(mut state: TongitsState, seat_id: u64) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Draw)?;
    let drawn = state.private.stock.pop().ok_or(TongitsError::StockEmpty)?;

    let hand = state.private.hands.get_mut(&seat_id).ok_or(TongitsError::NotYourTurn)?;
    hand.push(drawn);
    sort_tongits_hand(hand);
    let hand_count = hand.len();

    state.public.stock_count = state.private.stock.len();
    state.public.last_stock_drawer_seat_id = Some(seat_id);
    state.public.turn_phase = TurnPhase::Play;
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.hand_count = hand_count;
        seat.turns_taken += 1;
    }

    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "draw_stock".into(),
            label: "Drew from Stock".into(),
            cards: Vec::new(),
        },
    );

    Ok(TongitsTransition::unchanged(state))
}

pub fn apply_pickup_discard(
    mut state: TongitsState,
    seat_id: u64,
    hand_cards: &[Card],
) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Draw)?;
    let top = state.public.discard_pile_top.ok_or(TongitsError::DiscardPileEmpty)?;
    if hand_cards.len() < 2 {
        return Err(TongitsError::PickupRequiresNewMeld);
    }
    ensure_unique(hand_cards)?;
    if hand_cards.contains(&top) {
        return Err(TongitsError::DuplicateCards);
    }
    ensure_in_hand(&state, seat_id, hand_cards)?;

    let mut combined = Vec::with_capacity(hand_cards.len() + 1);
    combined.push(top);
    combined.extend_from_slice(hand_cards);
    let kind = validate_meld(&combined)?;
    sort_tongits_hand(&mut combined);

    remove_from_hand(&mut state, seat_id, hand_cards);
    state.public.discard_history.pop();
    state.public.discard_pile_count = state.public.discard_history.len();
    state.public.discard_pile_top = state.public.discard_history.last().copied();

    let meld_id = next_meld_id(&state);
    state.private.meld_owner_cards.insert(meld_id.clone(), combined.clone());
    state.public.exposed_melds.push(ExposedMeld {
        id: meld_id,
        owner_seat_id: seat_id,
        kind,
        cards: combined.clone(),
    });

    let hand_count = hand_len(&state, seat_id);
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.hand_count = hand_count;
        seat.exposed_meld_count += 1;
        seat.turns_taken += 1;
    }
    state.public.turn_phase = TurnPhase::Play;

    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "pickup_discard".into(),
            label: format!("Picked up {} to meld", top.display_pretty()),
            cards: combined,
        },
    );

    let completed_hand = if hand_count == 0 {
        state.public.turn_count += 1;
        Some(complete_tongits_win(&mut state, seat_id))
    } else {
        None
    };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_expose_meld(
    mut state: TongitsState,
    seat_id: u64,
    cards: &[Card],
) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Play)?;
    ensure_unique(cards)?;
    ensure_in_hand(&state, seat_id, cards)?;
    let kind = validate_meld(cards)?;

    let mut sorted = cards.to_vec();
    sort_tongits_hand(&mut sorted);
    remove_from_hand(&mut state, seat_id, cards);

    let meld_id = next_meld_id(&state);
    state.private.meld_owner_cards.insert(meld_id.clone(), sorted.clone());
    state.public.exposed_melds.push(ExposedMeld {
        id: meld_id,
        owner_seat_id: seat_id,
        kind,
        cards: sorted.clone(),
    });

    let hand_count = hand_len(&state, seat_id);
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.hand_count = hand_count;
        seat.exposed_meld_count += 1;
    }

    let kind_label = match kind {
        MeldKind::Set => "Set",
        MeldKind::Run => "Run",
    };
    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "expose_meld".into(),
            label: format!("Exposed {kind_label} ({})", format_cards(&sorted)),
            cards: sorted,
        },
    );

    let completed_hand = if hand_count == 0 {
        state.public.turn_count += 1;
        Some(complete_tongits_win(&mut state, seat_id))
    } else {
        None
    };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_sapaw(
    mut state: TongitsState,
    seat_id: u64,
    meld_id: &str,
    cards: &[Card],
) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Play)?;
    if cards.is_empty() {
        return Err(TongitsError::EmptySelection);
    }
    ensure_unique(cards)?;
    ensure_in_hand(&state, seat_id, cards)?;

    let meld_idx = state
        .public
        .exposed_melds
        .iter()
        .position(|m| m.id == meld_id)
        .ok_or(TongitsError::MeldNotFound)?;
    let owner_seat_id = state.public.exposed_melds[meld_idx].owner_seat_id;
    let combined = validate_sapaw(&state.public.exposed_melds[meld_idx], cards)?;

    remove_from_hand(&mut state, seat_id, cards);
    let existing_cards = state.public.exposed_melds[meld_idx].cards.clone();
    let owner_entry = state
        .private
        .meld_owner_cards
        .entry(meld_id.to_string())
        .or_insert(existing_cards);
    if seat_id == owner_seat_id {
        owner_entry.extend_from_slice(cards);
        sort_tongits_hand(owner_entry);
    }
    state.public.exposed_melds[meld_idx].cards = combined;

    let mut added_sorted = cards.to_vec();
    sort_tongits_hand(&mut added_sorted);
    let hand_count = hand_len(&state, seat_id);
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.hand_count = hand_count;
    }
    if owner_seat_id != seat_id
        && let Some(owner) = seat_mut(&mut state, owner_seat_id)
    {
        owner.fight_blocked = true;
    }

    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "sapaw".into(),
            label: format!("Sapaw {}", format_cards(&added_sorted)),
            cards: added_sorted,
        },
    );

    let completed_hand = if hand_count == 0 {
        state.public.turn_count += 1;
        Some(complete_tongits_win(&mut state, seat_id))
    } else {
        None
    };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_discard(mut state: TongitsState, seat_id: u64, card: Card) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Play)?;
    ensure_in_hand(&state, seat_id, &[card])?;

    remove_from_hand(&mut state, seat_id, &[card]);
    state.public.discard_history.push(card);
    state.public.discard_pile_top = Some(card);
    state.public.discard_pile_count = state.public.discard_history.len();
    state.public.turn_count += 1;

    let hand_count = hand_len(&state, seat_id);
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.hand_count = hand_count;
        seat.fight_blocked = false;
    }

    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "discard".into(),
            label: format!("Discarded {}", card.display_pretty()),
            cards: vec![card],
        },
    );

    let completed_hand = if hand_count == 0 {
        Some(complete_tongits_win(&mut state, seat_id))
    } else if state.private.stock.is_empty() {
        Some(resolve_stock_out(&mut state))
    } else {
        if let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id) {
            state.public.current_seat_id = Some(next_id);
            state.public.turn_phase = TurnPhase::Draw;
        }
        None
    };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_call_fight(mut state: TongitsState, seat_id: u64) -> Result<TongitsTransition, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Draw)?;
    let seat = state
        .public
        .seats
        .iter()
        .find(|s| s.seat_id == seat_id)
        .ok_or(TongitsError::NotYourTurn)?;
    if seat.exposed_meld_count == 0 {
        return Err(TongitsError::FightRequiresExposedMeld);
    }
    if seat.fight_blocked {
        return Err(TongitsError::FightBlockedBySapaw);
    }
    let caller_player_id = seat.player_id;

    let mut responses = BTreeMap::new();
    for other in &state.public.seats {
        if other.seat_id != seat_id && other.status == SeatStatus::Active {
            responses.insert(other.seat_id, FightResponse::Pending);
        }
    }

    state.public.phase = TongitsPhase::Fighting;
    state.public.fight = Some(TongitsFightState {
        caller_seat_id: seat_id,
        caller_player_id,
        responses,
        response_order: Vec::new(),
    });

    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "fight".into(),
            label: "Called Fight!".into(),
            cards: Vec::new(),
        },
    );

    let completed_hand = if state.public.fight.as_ref().is_some_and(|f| f.responses.is_empty()) {
        resolve_fight(&mut state)
    } else {
        None
    };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_fight_response(
    mut state: TongitsState,
    seat_id: u64,
    decision: FightResponse,
) -> Result<TongitsTransition, TongitsError> {
    if state.public.phase != TongitsPhase::Fighting {
        return Err(TongitsError::NoActiveFight);
    }
    if !matches!(decision, FightResponse::Challenge | FightResponse::Fold) {
        return Err(TongitsError::InvalidFightResponse);
    }
    if !state
        .public
        .seats
        .iter()
        .any(|s| s.seat_id == seat_id && s.status == SeatStatus::Active)
    {
        return Err(TongitsError::NotFightResponder);
    }

    let fight = state.public.fight.as_mut().ok_or(TongitsError::NoActiveFight)?;
    let Some(current) = fight.responses.get_mut(&seat_id) else {
        return Err(TongitsError::NotFightResponder);
    };
    if *current != FightResponse::Pending {
        return Err(TongitsError::AlreadyResponded);
    }
    *current = decision;
    if !fight.response_order.contains(&seat_id) {
        fight.response_order.push(seat_id);
    }

    let (action, label) = match decision {
        FightResponse::Challenge => ("fight_challenge", "Challenged Fight"),
        FightResponse::Fold => ("fight_fold", "Folded"),
        FightResponse::Pending => unreachable!(),
    };
    let all_responded = fight.responses.values().all(|r| *r != FightResponse::Pending);
    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: action.into(),
            label: label.into(),
            cards: Vec::new(),
        },
    );

    let completed_hand = if all_responded { resolve_fight(&mut state) } else { None };

    Ok(TongitsTransition { state, completed_hand })
}

pub fn apply_skip(mut state: TongitsState, seat_id: u64) -> TongitsTransition {
    if state.public.phase == TongitsPhase::Fighting {
        let is_pending = state
            .public
            .fight
            .as_ref()
            .and_then(|f| f.responses.get(&seat_id))
            .is_some_and(|r| *r == FightResponse::Pending);
        let mut completed_hand = None;
        if is_pending {
            if let Some(fight) = state.public.fight.as_mut() {
                fight.responses.insert(seat_id, FightResponse::Fold);
                if !fight.response_order.contains(&seat_id) {
                    fight.response_order.push(seat_id);
                }
            }
            push_event(
                &mut state,
                TongitsActionRecord {
                    seat_id,
                    action: "skip".into(),
                    label: "Auto-folded by Host skip".into(),
                    cards: Vec::new(),
                },
            );
            if state
                .public
                .fight
                .as_ref()
                .is_some_and(|f| f.responses.values().all(|r| *r != FightResponse::Pending))
            {
                completed_hand = resolve_fight(&mut state);
            }
        }
        return TongitsTransition { state, completed_hand };
    }

    if state.public.phase != TongitsPhase::Playing {
        return TongitsTransition::unchanged(state);
    }
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.fight_blocked = false;
    }
    let was_current = state.public.current_seat_id == Some(seat_id);
    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "skip".into(),
            label: "Turn skipped by Host".into(),
            cards: Vec::new(),
        },
    );

    let completed_hand = if was_current {
        if state.private.stock.is_empty() {
            state.public.turn_count += 1;
            Some(resolve_stock_out(&mut state))
        } else {
            if let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id) {
                state.public.current_seat_id = Some(next_id);
                state.public.turn_phase = TurnPhase::Draw;
            }
            None
        }
    } else {
        None
    };
    TongitsTransition { state, completed_hand }
}

pub fn apply_forfeit(mut state: TongitsState, seat_id: u64) -> TongitsTransition {
    if !matches!(
        state.public.phase,
        TongitsPhase::Playing | TongitsPhase::Fighting | TongitsPhase::HandOver
    ) {
        return TongitsTransition::unchanged(state);
    }
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.status = SeatStatus::Forfeited;
        seat.fight_blocked = false;
    }
    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "forfeit".into(),
            label: "Forfeited".into(),
            cards: Vec::new(),
        },
    );

    let active_seats: Vec<u64> = state
        .public
        .seats
        .iter()
        .filter(|s| s.status == SeatStatus::Active)
        .map(|s| s.seat_id)
        .collect();

    if state.public.phase == TongitsPhase::HandOver {
        if active_seats.len() == 1 {
            let winner_seat_id = active_seats[0];
            let winner_player_id = state
                .public
                .seats
                .iter()
                .find(|s| s.seat_id == winner_seat_id)
                .map(|s| s.player_id);
            let mut standings: Vec<TongitsStandingEntry> = state
                .public
                .seats
                .iter()
                .map(|seat| {
                    let is_winner = seat.seat_id == winner_seat_id;
                    let hand_count = state
                        .private
                        .hands
                        .get(&seat.seat_id)
                        .map(|v| v.len())
                        .unwrap_or(seat.hand_count);
                    TongitsStandingEntry {
                        seat_id: seat.seat_id,
                        player_id: seat.player_id,
                        placement: if is_winner { 1 } else { 2 },
                        outcome: if is_winner {
                            SeatOutcome::Win
                        } else {
                            SeatOutcome::Forfeited
                        },
                        hand_count,
                        deadwood: 0,
                        is_burned: seat.is_burned,
                        secret_melds: Vec::new(),
                        deadwood_cards: Vec::new(),
                        revealed: false,
                        fight_role: None,
                    }
                })
                .collect();
            standings.sort_by_key(|entry| (if entry.seat_id == winner_seat_id { 0 } else { 1 }, entry.seat_id));
            for (idx, entry) in standings.iter_mut().enumerate() {
                entry.placement = (idx as i32) + 1;
            }

            state.public.phase = TongitsPhase::Completed;
            state.public.current_seat_id = None;
            state.public.fight = None;
            state.public.winner_seat_id = Some(winner_seat_id);
            state.public.winner_player_id = winner_player_id;
            state.public.win_method = Some("forfeit".into());
            state.public.win_reason = Some("forfeit".into());
            state.public.standings = standings;
        }
        return TongitsTransition::unchanged(state);
    }

    if active_seats.len() == 1 {
        state.public.fight = None;
        let completed_hand = complete_win_with_method(
            &mut state,
            active_seats[0],
            "forfeit",
            "forfeit",
            SeatOutcome::Win,
            false,
            &[],
        );
        return TongitsTransition {
            state,
            completed_hand: Some(completed_hand),
        };
    }

    if state.public.phase == TongitsPhase::Fighting {
        let caller_forfeited = state.public.fight.as_ref().is_some_and(|f| f.caller_seat_id == seat_id);
        let mut completed_hand = None;
        if caller_forfeited {
            state.public.fight = None;
            state.public.phase = TongitsPhase::Playing;
            if let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id) {
                state.public.current_seat_id = Some(next_id);
                state.public.turn_phase = TurnPhase::Draw;
            }
        } else if let Some(fight) = state.public.fight.as_mut() {
            fight.responses.remove(&seat_id);
            if fight.responses.values().all(|r| *r != FightResponse::Pending) {
                completed_hand = resolve_fight(&mut state);
            }
        }
        return TongitsTransition { state, completed_hand };
    }

    let completed_hand = if state.public.current_seat_id == Some(seat_id) {
        if state.private.stock.is_empty() {
            state.public.turn_count += 1;
            Some(resolve_stock_out(&mut state))
        } else {
            if let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id) {
                state.public.current_seat_id = Some(next_id);
                state.public.turn_phase = TurnPhase::Draw;
            }
            None
        }
    } else {
        None
    };

    TongitsTransition { state, completed_hand }
}

fn resolve_fight(state: &mut TongitsState) -> Option<CompletedHandStats> {
    let fight = state.public.fight.clone()?;
    let caller_seat_id = fight.caller_seat_id;
    let challengers: Vec<u64> = state
        .public
        .seats
        .iter()
        .filter(|s| {
            s.status == SeatStatus::Active && fight.responses.get(&s.seat_id) == Some(&FightResponse::Challenge)
        })
        .map(|s| s.seat_id)
        .collect();

    state.public.fight = None;
    state.public.turn_count += 1;

    if challengers.is_empty() {
        push_event(
            state,
            TongitsActionRecord {
                seat_id: caller_seat_id,
                action: "fight_won".into(),
                label: "Won Fight (all opponents folded)".into(),
                cards: Vec::new(),
            },
        );
        let fight_roles: Vec<(u64, String)> = state
            .public
            .seats
            .iter()
            .filter(|s| s.status == SeatStatus::Active)
            .map(|s| {
                let role = if s.seat_id == caller_seat_id { "caller" } else { "fold" };
                (s.seat_id, role.to_string())
            })
            .collect();
        return Some(complete_fight_win(
            state,
            caller_seat_id,
            "fight_fold",
            &[],
            &fight_roles,
        ));
    }

    // Showdown among caller and challengers only.
    let mut revealed_ids = vec![caller_seat_id];
    revealed_ids.extend_from_slice(&challengers);

    // Lower tuple wins: (deadwood, is_caller_penalty, response_order_idx, seat_id).
    // On a tie between caller and any Challenger, Challenger beats caller (0 < 1).
    let mut candidates: Vec<(u32, u8, usize, u64)> = revealed_ids
        .iter()
        .map(|&sid| {
            let cards = state.private.hands.get(&sid).map(|v| v.as_slice()).unwrap_or(&[]);
            let eval = evaluate_secret_melds(cards);
            let is_caller = u8::from(sid == caller_seat_id);
            let order_idx = fight
                .response_order
                .iter()
                .position(|&r| r == sid)
                .unwrap_or(usize::MAX);
            (eval.deadwood, is_caller, order_idx, sid)
        })
        .collect();
    candidates.sort();
    let winner_seat_id = candidates[0].3;

    let fight_roles: Vec<(u64, String)> = state
        .public
        .seats
        .iter()
        .filter(|s| s.status == SeatStatus::Active)
        .map(|s| {
            let role = if s.seat_id == caller_seat_id {
                "caller"
            } else if challengers.contains(&s.seat_id) {
                "challenge"
            } else {
                "fold"
            };
            (s.seat_id, role.to_string())
        })
        .collect();

    push_event(
        state,
        TongitsActionRecord {
            seat_id: winner_seat_id,
            action: "fight_won".into(),
            label: format!("Won Fight showdown ({} deadwood)", candidates[0].0),
            cards: Vec::new(),
        },
    );

    Some(complete_fight_win(
        state,
        winner_seat_id,
        "fight_showdown",
        &revealed_ids,
        &fight_roles,
    ))
}

fn complete_fight_win(
    state: &mut TongitsState,
    winner_seat_id: u64,
    win_reason: &str,
    revealed_seat_ids: &[u64],
    fight_roles: &[(u64, String)],
) -> CompletedHandStats {
    let winner_player_id = state
        .public
        .seats
        .iter()
        .find(|s| s.seat_id == winner_seat_id)
        .map(|s| s.player_id);

    let mut standings: Vec<TongitsStandingEntry> = state
        .public
        .seats
        .iter()
        .map(|seat| {
            let is_revealed = revealed_seat_ids.contains(&seat.seat_id);
            let fight_role = fight_roles
                .iter()
                .find(|(sid, _)| *sid == seat.seat_id)
                .map(|(_, role)| role.clone());
            let cards = state
                .private
                .hands
                .get(&seat.seat_id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let (deadwood, secret_melds, deadwood_cards) = if is_revealed {
                let eval = evaluate_secret_melds(cards);
                (eval.deadwood, eval.secret_melds, eval.deadwood_cards)
            } else {
                (0, Vec::new(), Vec::new())
            };
            let outcome = if seat.seat_id == winner_seat_id {
                SeatOutcome::Win
            } else if seat.status == SeatStatus::Forfeited {
                SeatOutcome::Forfeited
            } else if fight_role.as_deref() == Some("fold") {
                SeatOutcome::Fold
            } else {
                SeatOutcome::Loss
            };
            TongitsStandingEntry {
                seat_id: seat.seat_id,
                player_id: seat.player_id,
                placement: if seat.seat_id == winner_seat_id { 1 } else { 2 },
                outcome,
                hand_count: cards.len(),
                deadwood,
                is_burned: seat.is_burned,
                secret_melds,
                deadwood_cards,
                revealed: is_revealed,
                fight_role,
            }
        })
        .collect();

    standings.sort_by_key(|entry| {
        let tier = if entry.seat_id == winner_seat_id {
            0
        } else if entry.outcome == SeatOutcome::Forfeited {
            3
        } else if entry.revealed {
            1
        } else {
            2
        };
        (tier, entry.deadwood, entry.hand_count, entry.seat_id)
    });
    for (idx, entry) in standings.iter_mut().enumerate() {
        entry.placement = (idx as i32) + 1;
    }

    finalize_hand(
        state,
        winner_seat_id,
        winner_player_id,
        "fight",
        win_reason,
        standings,
        Vec::new(),
    )
}

fn resolve_stock_out(state: &mut TongitsState) -> CompletedHandStats {
    let mut burned_seat_ids = Vec::new();
    for seat in &mut state.public.seats {
        if seat.status == SeatStatus::Active {
            let is_burned = seat.exposed_meld_count == 0;
            seat.is_burned = is_burned;
            if is_burned {
                burned_seat_ids.push(seat.seat_id);
            }
        }
    }

    let active_seats: Vec<TongitsSeatPublic> = state
        .public
        .seats
        .iter()
        .filter(|s| s.status == SeatStatus::Active)
        .cloned()
        .collect();
    let any_non_burned = active_seats.iter().any(|s| !s.is_burned);
    let last_drawer = state.public.last_stock_drawer_seat_id;

    let mut ranked: Vec<(u8, u32, u8, usize, u64)> = active_seats
        .iter()
        .enumerate()
        .map(|(seat_idx, seat)| {
            let cards = state
                .private
                .hands
                .get(&seat.seat_id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let eval = evaluate_secret_melds(cards);
            let burned_tier = if any_non_burned && seat.is_burned { 1 } else { 0 };
            let drawer_tier = if Some(seat.seat_id) == last_drawer { 0 } else { 1 };
            (burned_tier, eval.deadwood, drawer_tier, seat_idx, seat.seat_id)
        })
        .collect();
    ranked.sort();
    let winner_seat_id = ranked[0].4;
    let revealed_ids: Vec<u64> = active_seats.iter().map(|s| s.seat_id).collect();

    push_event(
        state,
        TongitsActionRecord {
            seat_id: winner_seat_id,
            action: "stock_out".into(),
            label: format!("Stock-out showdown won ({} deadwood)", ranked[0].1),
            cards: Vec::new(),
        },
    );

    let stats = complete_win_with_method(
        state,
        winner_seat_id,
        "stock_out",
        "stock_out",
        SeatOutcome::Win,
        true,
        &revealed_ids,
    );
    state.public.last_hand_burned_seat_ids = burned_seat_ids;
    stats
}

fn complete_tongits_win(state: &mut TongitsState, winner_seat_id: u64) -> CompletedHandStats {
    push_event(
        state,
        TongitsActionRecord {
            seat_id: winner_seat_id,
            action: "tongits".into(),
            label: "TONGITS!".into(),
            cards: Vec::new(),
        },
    );
    let active_ids: Vec<u64> = state
        .public
        .seats
        .iter()
        .filter(|s| s.status == SeatStatus::Active)
        .map(|s| s.seat_id)
        .collect();
    complete_win_with_method(
        state,
        winner_seat_id,
        "tongits",
        "tongits",
        SeatOutcome::TongitsWin,
        false,
        &active_ids,
    )
}

fn complete_win_with_method(
    state: &mut TongitsState,
    winner_seat_id: u64,
    method: &str,
    win_reason: &str,
    winner_outcome: SeatOutcome,
    mark_burned_outcome: bool,
    revealed_seat_ids: &[u64],
) -> CompletedHandStats {
    let winner_player_id = state
        .public
        .seats
        .iter()
        .find(|s| s.seat_id == winner_seat_id)
        .map(|s| s.player_id);
    let any_non_burned = state
        .public
        .seats
        .iter()
        .any(|s| s.status == SeatStatus::Active && !s.is_burned);
    let last_drawer = state.public.last_stock_drawer_seat_id;

    let mut standings: Vec<TongitsStandingEntry> = state
        .public
        .seats
        .iter()
        .map(|seat| {
            let cards = state
                .private
                .hands
                .get(&seat.seat_id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let revealed = revealed_seat_ids.contains(&seat.seat_id);
            let (deadwood, secret_melds, deadwood_cards) = if revealed {
                let eval = evaluate_secret_melds(cards);
                (eval.deadwood, eval.secret_melds, eval.deadwood_cards)
            } else {
                (0, Vec::new(), Vec::new())
            };
            let outcome = if seat.seat_id == winner_seat_id {
                winner_outcome
            } else if seat.status == SeatStatus::Forfeited {
                SeatOutcome::Forfeited
            } else if mark_burned_outcome && seat.is_burned {
                SeatOutcome::Burned
            } else {
                SeatOutcome::Loss
            };
            TongitsStandingEntry {
                seat_id: seat.seat_id,
                player_id: seat.player_id,
                placement: if seat.seat_id == winner_seat_id { 1 } else { 2 },
                outcome,
                hand_count: cards.len(),
                deadwood,
                is_burned: seat.is_burned,
                secret_melds,
                deadwood_cards,
                revealed,
                fight_role: None,
            }
        })
        .collect();

    standings.sort_by_key(|entry| {
        let tier = if entry.seat_id == winner_seat_id {
            0
        } else if entry.outcome == SeatOutcome::Forfeited {
            3
        } else if mark_burned_outcome && any_non_burned && entry.is_burned {
            2
        } else {
            1
        };
        let drawer_tier = if method == "stock_out" && Some(entry.seat_id) == last_drawer {
            0
        } else {
            1
        };
        (tier, entry.deadwood, drawer_tier, entry.hand_count, entry.seat_id)
    });
    for (idx, entry) in standings.iter_mut().enumerate() {
        entry.placement = (idx as i32) + 1;
    }

    let burned_seat_ids: Vec<u64> = state
        .public
        .seats
        .iter()
        .filter(|s| s.is_burned)
        .map(|s| s.seat_id)
        .collect();
    finalize_hand(
        state,
        winner_seat_id,
        winner_player_id,
        method,
        win_reason,
        standings,
        burned_seat_ids,
    )
}

fn finalize_hand(
    state: &mut TongitsState,
    winner_seat_id: u64,
    winner_player_id: Option<u64>,
    method: &str,
    win_reason: &str,
    standings: Vec<TongitsStandingEntry>,
    burned_seat_ids: Vec<u64>,
) -> CompletedHandStats {
    if let Some(wpid) = winner_player_id {
        if state.public.streak_player_id == Some(wpid) {
            state.public.streak_count += 1;
        } else {
            state.public.streak_player_id = Some(wpid);
            state.public.streak_seat_id = Some(winner_seat_id);
            state.public.streak_count = 1;
        }

        state.public.hand_history.push(TongitsHandHistoryEntry {
            hand_number: state.public.hand_number,
            winner_seat_id,
            winner_player_id: wpid,
            win_method: method.to_string(),
            win_reason: Some(win_reason.to_string()),
            turn_count: state.public.turn_count,
            burned_seat_ids: burned_seat_ids.clone(),
        });
    }

    let completes_match = !state.public.jackpot_mode || state.public.streak_count >= 2 || method == "forfeit";

    state.public.phase = if completes_match {
        TongitsPhase::Completed
    } else {
        TongitsPhase::HandOver
    };
    state.public.current_seat_id = None;
    state.public.fight = None;
    state.public.winner_seat_id = Some(winner_seat_id);
    state.public.winner_player_id = winner_player_id;
    state.public.win_method = Some(method.to_string());
    state.public.win_reason = Some(win_reason.to_string());
    state.public.last_hand_burned_seat_ids = burned_seat_ids;
    state.public.standings = standings;

    let seat_results = state
        .public
        .seats
        .iter()
        .map(|seat| {
            let is_winner = seat.seat_id == winner_seat_id;
            let cards = state
                .private
                .hands
                .get(&seat.seat_id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            CompletedHandSeatStat {
                seat_id: seat.seat_id,
                player_id: seat.player_id,
                is_winner,
                win_method: if is_winner { Some(method.to_string()) } else { None },
                is_burned: seat.is_burned,
                deadwood: evaluate_secret_melds(cards).deadwood,
            }
        })
        .collect();

    let exposed_melds = state
        .public
        .exposed_melds
        .iter()
        .filter_map(|meld| {
            let owner = state.public.seats.iter().find(|s| s.seat_id == meld.owner_seat_id)?;
            Some(CompletedHandMeldStat {
                player_id: owner.player_id,
                kind: meld.kind,
                cards: state.meld_owner_cards(&meld.id).to_vec(),
            })
        })
        .collect();

    CompletedHandStats {
        hand_number: state.public.hand_number,
        turn_count: state.public.turn_count,
        seat_results,
        exposed_melds,
    }
}

fn ensure_turn(state: &TongitsState, seat_id: u64, required_phase: TurnPhase) -> Result<(), TongitsError> {
    if state.public.phase != TongitsPhase::Playing {
        return Err(TongitsError::MatchCompleted);
    }
    if state.public.current_seat_id != Some(seat_id) {
        return Err(TongitsError::NotYourTurn);
    }
    let Some(seat) = state.public.seats.iter().find(|s| s.seat_id == seat_id) else {
        return Err(TongitsError::NotYourTurn);
    };
    if seat.status != SeatStatus::Active {
        return Err(TongitsError::NotYourTurn);
    }
    if state.public.turn_phase != required_phase {
        return Err(match required_phase {
            TurnPhase::Draw => TongitsError::AlreadyDrew,
            TurnPhase::Play => TongitsError::MustDrawFirst,
        });
    }
    Ok(())
}

fn ensure_unique(cards: &[Card]) -> Result<(), TongitsError> {
    let mut seen = HashSet::with_capacity(cards.len());
    for card in cards {
        if !seen.insert(*card) {
            return Err(TongitsError::DuplicateCards);
        }
    }
    Ok(())
}

fn ensure_in_hand(state: &TongitsState, seat_id: u64, cards: &[Card]) -> Result<(), TongitsError> {
    let hand = state.private.hands.get(&seat_id).ok_or(TongitsError::NotYourTurn)?;
    for card in cards {
        if !hand.contains(card) {
            return Err(TongitsError::CardsNotInHand);
        }
    }
    Ok(())
}

fn remove_from_hand(state: &mut TongitsState, seat_id: u64, cards: &[Card]) {
    if let Some(hand) = state.private.hands.get_mut(&seat_id) {
        hand.retain(|c| !cards.contains(c));
    }
}

fn hand_len(state: &TongitsState, seat_id: u64) -> usize {
    state.private.hands.get(&seat_id).map(|h| h.len()).unwrap_or(0)
}

fn seat_mut(state: &mut TongitsState, seat_id: u64) -> Option<&mut TongitsSeatPublic> {
    state.public.seats.iter_mut().find(|s| s.seat_id == seat_id)
}

fn next_meld_id(state: &TongitsState) -> String {
    format!("m{}", state.public.exposed_melds.len() + 1)
}

fn next_active_seat_id(seats: &[TongitsSeatPublic], current_seat_id: u64) -> Option<u64> {
    let idx = seats.iter().position(|s| s.seat_id == current_seat_id)?;
    for offset in 1..=seats.len() {
        let candidate = &seats[(idx + offset) % seats.len()];
        if candidate.status == SeatStatus::Active && candidate.seat_id != current_seat_id {
            return Some(candidate.seat_id);
        }
    }
    None
}

fn push_event(state: &mut TongitsState, record: TongitsActionRecord) {
    state.public.last_action = Some(record.clone());
    state.public.events.push(record);
    if state.public.events.len() > 20 {
        let drain = state.public.events.len() - 20;
        state.public.events.drain(0..drain);
    }
}

fn format_cards(cards: &[Card]) -> String {
    cards.iter().map(|c| c.display_pretty()).collect::<Vec<_>>().join(" ")
}
