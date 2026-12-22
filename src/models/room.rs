use laravel::auth::policy;
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use qrcode::QrCode;
use qrcode::render::svg;
use serde::{Deserialize, Serialize};

use crate::models::{GameMatch, Player};

const ROOM_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const ROOM_CODE_LEN: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GameKind {
    Wordy,
    PusoyDos,
    Tongits,
}

impl GameKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wordy => "Wordy",
            Self::PusoyDos => "Pusoy Dos",
            Self::Tongits => "Tongits",
        }
    }

    pub fn min_players(self) -> usize {
        match self {
            Self::Wordy | Self::PusoyDos | Self::Tongits => 2,
        }
    }

    pub fn max_players(self) -> usize {
        match self {
            Self::Wordy => 12,
            Self::PusoyDos => 10,
            Self::Tongits => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoomMembershipRole {
    Seated,
    Spectator,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::Json)]
pub struct WordySettings {
    pub rack_size: u8,
    pub round_seconds: u16,
    pub target_wins: u8,
}

impl Default for WordySettings {
    fn default() -> Self {
        Self {
            rack_size: 17,
            round_seconds: 10,
            target_wins: 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FlushTiebreak {
    #[default]
    RankFirst,
    SuitFirst,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StraightOrder {
    #[default]
    AceHigh,
    AceLow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EndMode {
    #[default]
    FirstOut,
    PlayToLast,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::Json)]
pub struct PusoyDosSettings {
    #[serde(default)]
    pub flush_tiebreak: FlushTiebreak,
    #[serde(default)]
    pub straight_order: StraightOrder,
    #[serde(default)]
    pub bombs_enabled: bool,
    #[serde(default)]
    pub end_mode: EndMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::Json, Default)]
pub struct TongitsSettings {
    pub jackpot_mode: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::Json)]
pub struct RoomSettings {
    #[serde(default)]
    pub wordy: WordySettings,
    #[serde(default)]
    pub pusoy_dos: PusoyDosSettings,
    #[serde(default)]
    pub tongits: TongitsSettings,
}

#[model(table = "rooms", route_key = "code")]
pub struct Room {
    pub id: u64,
    pub code: String,
    #[default]
    pub status: RoomStatus,
    pub host_id: u64,
    #[default]
    pub selected_game: GameKind,
    pub settings: RoomSettings,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "host_id")]
    pub host: BelongsTo<Player>,
    #[has_many]
    pub memberships: HasMany<RoomMembership>,
    #[has_many]
    pub matches: HasMany<GameMatch>,
}

impl Room {
    pub fn normalize_code(raw: &str) -> String {
        raw.trim().to_ascii_uppercase()
    }

    pub fn candidate_code() -> String {
        let raw = str::uuid();
        let bytes = raw.as_bytes();
        (0..ROOM_CODE_LEN)
            .map(|i| {
                let idx = (bytes[i] ^ bytes[i + 6]) as usize % ROOM_CODE_ALPHABET.len();
                ROOM_CODE_ALPHABET[idx] as char
            })
            .collect()
    }

    pub async fn generate_unique_code() -> laravel::Result<String> {
        for _ in 0..16 {
            let code = Self::candidate_code();
            let exists = Room::query().filter(Room::code.eq(&code)).exists().await?;
            if !exists {
                return Ok(code);
            }
        }
        Err(laravel::Error::msg("Could not generate a unique room code."))
    }

    pub fn qr_svg_for_url(url: &str) -> laravel::Result<String> {
        let code = QrCode::new(url.as_bytes())
            .map_err(|err| laravel::Error::msg(format!("Failed to build QR code: {err}")))?;
        Ok(code
            .render::<svg::Color<'_>>()
            .min_dimensions(192, 192)
            .quiet_zone(true)
            .dark_color(svg::Color("#18181b"))
            .light_color(svg::Color("#ffffff"))
            .build())
    }

    pub async fn membership_for(&self, player_id: u64) -> laravel::Result<Option<RoomMembership>> {
        RoomMembership::query()
            .filter(RoomMembership::room_id.eq(self.id) & RoomMembership::player_id.eq(player_id))
            .first()
            .await
    }

    pub async fn is_member(&self, player_id: u64) -> laravel::Result<bool> {
        RoomMembership::query()
            .filter(RoomMembership::room_id.eq(self.id) & RoomMembership::player_id.eq(player_id))
            .exists()
            .await
    }

    pub async fn find_open_by_code(code: &str) -> laravel::Result<Option<Room>> {
        let normalized = Self::normalize_code(code);
        Room::query()
            .filter(Room::code.eq(&normalized) & Room::status.eq(RoomStatus::Open))
            .first()
            .await
    }

    pub async fn active_match(&self) -> laravel::Result<Option<GameMatch>> {
        GameMatch::query()
            .filter(GameMatch::room_id.eq(self.id) & GameMatch::status.eq(crate::models::MatchStatus::Active))
            .order_by(GameMatch::id.desc())
            .first()
            .await
    }
}

#[model(table = "room_memberships")]
pub struct RoomMembership {
    pub id: u64,
    pub room_id: u64,
    pub player_id: u64,
    #[default]
    pub role: RoomMembershipRole,
    #[default]
    pub joined_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub room: BelongsTo<Room>,
    #[belongs_to]
    pub player: BelongsTo<Player>,
}

pub struct RoomPolicy;

#[policy]
impl RoomPolicy {
    pub fn manage(player: &Player, room: &Room) -> bool {
        room.host_id == player.id
    }
}

#[factory(Room)]
pub struct RoomFactory;

impl RoomFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Room> {
        let settings = RoomSettings::default();
        create!(Room {
            code: Room::candidate_code(),
            status: RoomStatus::Open,
            host: Player::factory(),
            selected_game: GameKind::Wordy,
            settings,
        })
    }
}
