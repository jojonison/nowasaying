use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatSnapshot {
    pub id: u64,
    pub player_id: u64,
    pub status: crate::models::SeatStatus,
}

/// Card suit ordered in Classic Filipino Pusoy Dos precedence (`Clubs < Spades < Hearts < Diamonds`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Suit {
    #[serde(rename = "C")]
    Clubs,
    #[serde(rename = "S")]
    Spades,
    #[serde(rename = "H")]
    Hearts,
    #[serde(rename = "D")]
    Diamonds,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Spades, Suit::Hearts, Suit::Diamonds];

    pub fn code(self) -> &'static str {
        match self {
            Self::Clubs => "C",
            Self::Spades => "S",
            Self::Hearts => "H",
            Self::Diamonds => "D",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Clubs => "♣",
            Self::Spades => "♠",
            Self::Hearts => "♥",
            Self::Diamonds => "♦",
        }
    }

    pub fn pusoy_order(self) -> u8 {
        match self {
            Self::Clubs => 0,
            Self::Spades => 1,
            Self::Hearts => 2,
            Self::Diamonds => 3,
        }
    }

    pub fn parse_code(code: &str) -> Option<Self> {
        match code.to_ascii_uppercase().as_str() {
            "C" | "♣" => Some(Self::Clubs),
            "S" | "♠" => Some(Self::Spades),
            "H" | "♥" => Some(Self::Hearts),
            "D" | "♦" => Some(Self::Diamonds),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rank {
    #[serde(rename = "2")]
    Two,
    #[serde(rename = "3")]
    Three,
    #[serde(rename = "4")]
    Four,
    #[serde(rename = "5")]
    Five,
    #[serde(rename = "6")]
    Six,
    #[serde(rename = "7")]
    Seven,
    #[serde(rename = "8")]
    Eight,
    #[serde(rename = "9")]
    Nine,
    #[serde(rename = "10")]
    Ten,
    #[serde(rename = "J")]
    Jack,
    #[serde(rename = "Q")]
    Queen,
    #[serde(rename = "K")]
    King,
    #[serde(rename = "A")]
    Ace,
}

impl Rank {
    pub const ALL_PUSOY_ORDER: [Rank; 13] = [
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
        Rank::Two,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Two => "2",
            Self::Three => "3",
            Self::Four => "4",
            Self::Five => "5",
            Self::Six => "6",
            Self::Seven => "7",
            Self::Eight => "8",
            Self::Nine => "9",
            Self::Ten => "10",
            Self::Jack => "J",
            Self::Queen => "Q",
            Self::King => "K",
            Self::Ace => "A",
        }
    }

    /// Classic Filipino Pusoy Dos rank strength: `3 (0) < 4 (1) < ... < A (11) < 2 (12)`.
    pub fn pusoy_order(self) -> u8 {
        match self {
            Self::Three => 0,
            Self::Four => 1,
            Self::Five => 2,
            Self::Six => 3,
            Self::Seven => 4,
            Self::Eight => 5,
            Self::Nine => 6,
            Self::Ten => 7,
            Self::Jack => 8,
            Self::Queen => 9,
            Self::King => 10,
            Self::Ace => 11,
            Self::Two => 12,
        }
    }

    /// Ace-low numeric value (`A=1, 2=2, ..., K=13`), reusable for Tongits runs and deadwood.
    pub fn face_value(self) -> u8 {
        match self {
            Self::Ace => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
            Self::Six => 6,
            Self::Seven => 7,
            Self::Eight => 8,
            Self::Nine => 9,
            Self::Ten => 10,
            Self::Jack => 11,
            Self::Queen => 12,
            Self::King => 13,
        }
    }

    pub fn parse_code(code: &str) -> Option<Self> {
        match code.to_ascii_uppercase().as_str() {
            "2" => Some(Self::Two),
            "3" => Some(Self::Three),
            "4" => Some(Self::Four),
            "5" => Some(Self::Five),
            "6" => Some(Self::Six),
            "7" => Some(Self::Seven),
            "8" => Some(Self::Eight),
            "9" => Some(Self::Nine),
            "10" => Some(Self::Ten),
            "J" => Some(Self::Jack),
            "Q" => Some(Self::Queen),
            "K" => Some(Self::King),
            "A" => Some(Self::Ace),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Card {
    pub rank: Rank,
    pub suit: Suit,
}

impl Card {
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Self { rank, suit }
    }

    pub fn display_pretty(self) -> String {
        format!("{}{}", self.rank.code(), self.suit.symbol())
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.len() < 2 {
            return None;
        }
        let split_at = trimmed.char_indices().last().map(|(idx, _)| idx)?;
        let (rank_part, suit_part) = trimmed.split_at(split_at);
        let rank = Rank::parse_code(rank_part)?;
        let suit = Suit::parse_code(suit_part)?;
        Some(Self { rank, suit })
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank.code(), self.suit.code())
    }
}

pub fn standard_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(52);
    for rank in Rank::ALL_PUSOY_ORDER {
        for suit in Suit::ALL {
            deck.push(Card::new(rank, suit));
        }
    }
    deck
}

/// Injectable deck shuffler seam so game handlers can be tested deterministically.
pub trait DeckShuffler: Send + Sync {
    fn shuffle(&self, deck: &mut Vec<Card>);
}

pub struct RandomDeckShuffler;

impl DeckShuffler for RandomDeckShuffler {
    fn shuffle(&self, deck: &mut Vec<Card>) {
        if deck.len() <= 1 {
            return;
        }
        let mut pool = Vec::new();
        for i in (1..deck.len()).rev() {
            if pool.len() < 4 {
                pool.extend_from_slice(laravel::str::uuid().as_bytes());
            }
            let value = u32::from_ne_bytes([
                pool.pop().unwrap_or(0),
                pool.pop().unwrap_or(0),
                pool.pop().unwrap_or(0),
                pool.pop().unwrap_or(0),
            ]);
            let j = (value as usize) % (i + 1);
            deck.swap(i, j);
        }
    }
}

/// Deterministic shuffler for tests; replaces the incoming deck with a preset card order.
pub struct FixedDeckShuffler {
    deck: Mutex<Vec<Card>>,
}

impl FixedDeckShuffler {
    pub fn new(deck: Vec<Card>) -> Self {
        Self { deck: Mutex::new(deck) }
    }
}

impl DeckShuffler for FixedDeckShuffler {
    fn shuffle(&self, deck: &mut Vec<Card>) {
        let fixed = self.deck.lock().expect("fixed shuffler lock poisoned").clone();
        *deck = fixed;
    }
}
