use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::games::cards::Card;
use crate::models::SeatStatus;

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
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnPhase {
    Draw,
    Play,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatSnapshot {
    pub id: u64,
    pub player_id: u64,
    pub status: SeatStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposedMeld {
    pub id: String,
    pub owner_seat_id: u64,
    pub kind: MeldKind,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
pub struct TongitsActionRecord {
    pub seat_id: u64,
    pub action: String,
    pub label: String,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TongitsStandingEntry {
    pub seat_id: u64,
    pub player_id: u64,
    pub placement: i32,
    pub outcome: String,
    pub hand_count: usize,
    pub deadwood: u32,
    pub is_burned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    pub turn_count: u32,
    pub jackpot_mode: bool,
    pub standings: Vec<TongitsStandingEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TongitsPrivateState {
    pub hands: BTreeMap<String, Vec<Card>>,
    /// Remaining face-down Stock cards; the last element is popped first on draw.
    pub stock: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TongitsState {
    pub public: TongitsPublicState,
    pub private: TongitsPrivateState,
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
        hands.insert(seat.id.to_string(), hand);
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
            turn_count: 0,
            jackpot_mode,
            standings: Vec::new(),
        },
        private: TongitsPrivateState { hands, stock },
    })
}

pub fn apply_draw_stock(mut state: TongitsState, seat_id: u64) -> Result<TongitsState, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Draw)?;
    let drawn = state.private.stock.pop().ok_or(TongitsError::StockEmpty)?;

    let key = seat_id.to_string();
    let hand = state.private.hands.get_mut(&key).ok_or(TongitsError::NotYourTurn)?;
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

    Ok(state)
}

pub fn apply_pickup_discard(
    mut state: TongitsState,
    seat_id: u64,
    hand_cards: &[Card],
) -> Result<TongitsState, TongitsError> {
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

    if hand_count == 0 {
        state.public.turn_count += 1;
        complete_tongits_win(&mut state, seat_id);
    }

    Ok(state)
}

pub fn apply_expose_meld(mut state: TongitsState, seat_id: u64, cards: &[Card]) -> Result<TongitsState, TongitsError> {
    ensure_turn(&state, seat_id, TurnPhase::Play)?;
    ensure_unique(cards)?;
    ensure_in_hand(&state, seat_id, cards)?;
    let kind = validate_meld(cards)?;

    let mut sorted = cards.to_vec();
    sort_tongits_hand(&mut sorted);
    remove_from_hand(&mut state, seat_id, cards);

    let meld_id = next_meld_id(&state);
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

    if hand_count == 0 {
        state.public.turn_count += 1;
        complete_tongits_win(&mut state, seat_id);
    }

    Ok(state)
}

pub fn apply_sapaw(
    mut state: TongitsState,
    seat_id: u64,
    meld_id: &str,
    cards: &[Card],
) -> Result<TongitsState, TongitsError> {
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

    if hand_count == 0 {
        state.public.turn_count += 1;
        complete_tongits_win(&mut state, seat_id);
    }

    Ok(state)
}

pub fn apply_discard(mut state: TongitsState, seat_id: u64, card: Card) -> Result<TongitsState, TongitsError> {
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

    if hand_count == 0 {
        complete_tongits_win(&mut state, seat_id);
    } else if let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id) {
        state.public.current_seat_id = Some(next_id);
        state.public.turn_phase = TurnPhase::Draw;
    }

    Ok(state)
}

pub fn apply_skip(mut state: TongitsState, seat_id: u64) -> TongitsState {
    if state.public.phase != TongitsPhase::Playing {
        return state;
    }
    if let Some(seat) = seat_mut(&mut state, seat_id) {
        seat.fight_blocked = false;
    }
    if state.public.current_seat_id == Some(seat_id)
        && let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id)
    {
        state.public.current_seat_id = Some(next_id);
        state.public.turn_phase = TurnPhase::Draw;
    }
    push_event(
        &mut state,
        TongitsActionRecord {
            seat_id,
            action: "skip".into(),
            label: "Turn skipped by Host".into(),
            cards: Vec::new(),
        },
    );
    state
}

pub fn apply_forfeit(mut state: TongitsState, seat_id: u64) -> TongitsState {
    if state.public.phase != TongitsPhase::Playing {
        return state;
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

    if active_seats.len() == 1 {
        complete_win_with_method(&mut state, active_seats[0], "forfeit", "win");
    } else if state.public.current_seat_id == Some(seat_id)
        && let Some(next_id) = next_active_seat_id(&state.public.seats, seat_id)
    {
        state.public.current_seat_id = Some(next_id);
        state.public.turn_phase = TurnPhase::Draw;
    }

    state
}

fn complete_tongits_win(state: &mut TongitsState, winner_seat_id: u64) {
    push_event(
        state,
        TongitsActionRecord {
            seat_id: winner_seat_id,
            action: "tongits".into(),
            label: "TONGITS!".into(),
            cards: Vec::new(),
        },
    );
    complete_win_with_method(state, winner_seat_id, "tongits", "tongits_win");
}

fn complete_win_with_method(state: &mut TongitsState, winner_seat_id: u64, method: &str, winner_outcome: &str) {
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
            let cards = state
                .private
                .hands
                .get(&seat.seat_id.to_string())
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let deadwood = hand_deadwood(cards);
            let outcome = if seat.seat_id == winner_seat_id {
                winner_outcome.to_string()
            } else if seat.status == SeatStatus::Forfeited {
                "forfeited".to_string()
            } else {
                "loss".to_string()
            };
            TongitsStandingEntry {
                seat_id: seat.seat_id,
                player_id: seat.player_id,
                placement: if seat.seat_id == winner_seat_id { 1 } else { 2 },
                outcome,
                hand_count: cards.len(),
                deadwood,
                is_burned: seat.is_burned,
            }
        })
        .collect();

    standings.sort_by_key(|entry| {
        let tier = if entry.seat_id == winner_seat_id {
            0
        } else if entry.outcome == "forfeited" {
            2
        } else {
            1
        };
        (tier, entry.deadwood, entry.hand_count, entry.seat_id)
    });
    for (idx, entry) in standings.iter_mut().enumerate() {
        entry.placement = (idx as i32) + 1;
    }

    state.public.phase = TongitsPhase::Completed;
    state.public.current_seat_id = None;
    state.public.winner_seat_id = Some(winner_seat_id);
    state.public.winner_player_id = winner_player_id;
    state.public.win_method = Some(method.to_string());
    state.public.standings = standings;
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
    let hand = state
        .private
        .hands
        .get(&seat_id.to_string())
        .ok_or(TongitsError::NotYourTurn)?;
    for card in cards {
        if !hand.contains(card) {
            return Err(TongitsError::CardsNotInHand);
        }
    }
    Ok(())
}

fn remove_from_hand(state: &mut TongitsState, seat_id: u64, cards: &[Card]) {
    if let Some(hand) = state.private.hands.get_mut(&seat_id.to_string()) {
        hand.retain(|c| !cards.contains(c));
    }
}

fn hand_len(state: &TongitsState, seat_id: u64) -> usize {
    state
        .private
        .hands
        .get(&seat_id.to_string())
        .map(|h| h.len())
        .unwrap_or(0)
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
