use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;

use crate::events::RoomUpdated;
use crate::models::{
    EndMode, FlushTiebreak, GameKind, GameMatch, MatchStatus, Player, Room, RoomMembership, RoomMembershipRole,
    RoomPolicy, RoomSettings, RoomStatus, Seat, SeatStatus, StraightOrder,
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomDirectoryEntry {
    pub id: u64,
    pub code: String,
    pub host_username: String,
    pub player_count: usize,
    pub selected_game: GameKind,
    pub selected_game_label: &'static str,
    pub has_active_match: bool,
    pub active_match_game: Option<GameKind>,
    pub active_match_game_label: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMemberView {
    pub id: u64,
    pub player_id: u64,
    pub username: String,
    pub role: RoomMembershipRole,
    pub is_host: bool,
    pub joined_at: String,
}

#[derive(Clone, Debug, Default)]
pub struct WordySettingsPatch {
    pub rack_size: Option<u8>,
    pub round_seconds: Option<u16>,
    pub target_wins: Option<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct PusoyDosSettingsPatch {
    pub flush_tiebreak: Option<FlushTiebreak>,
    pub straight_order: Option<StraightOrder>,
    pub bombs_enabled: Option<bool>,
    pub end_mode: Option<EndMode>,
}

#[derive(Clone, Debug, Default)]
pub struct TongitsSettingsPatch {
    pub jackpot_mode: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct RoomSettingsPatch {
    pub selected_game: Option<GameKind>,
    pub wordy: Option<WordySettingsPatch>,
    pub pusoy_dos: Option<PusoyDosSettingsPatch>,
    pub tongits: Option<TongitsSettingsPatch>,
}

impl RoomSettingsPatch {
    pub fn has_updates(&self) -> bool {
        self.selected_game.is_some() || self.wordy.is_some() || self.pusoy_dos.is_some() || self.tongits.is_some()
    }
}

pub enum JoinOutcome {
    Joined(Box<RoomMembership>),
    BlockedByActiveForfeit,
}

pub enum EnterOutcome {
    Entered {
        membership: Box<RoomMembership>,
        active_match: Option<Box<GameMatch>>,
    },
    RedirectHome,
}

pub async fn open_directory() -> laravel::Result<Vec<RoomDirectoryEntry>> {
    let rooms = Room::query()
        .with(Room::host)
        .with_count(Room::memberships)
        .filter(Room::status.eq(RoomStatus::Open))
        .order_by(Room::updated_at.desc())
        .get()
        .await?;

    let room_ids: Vec<u64> = rooms.iter().map(|r| r.id).collect();
    let active_matches = GameMatch::query()
        .filter(GameMatch::room_id.is_in(&room_ids) & GameMatch::status.eq(MatchStatus::Active))
        .order_by(GameMatch::id.desc())
        .get()
        .await?;
    let mut active_by_room = HashMap::with_capacity(active_matches.len());
    for game_match in active_matches {
        active_by_room.entry(game_match.room_id).or_insert(game_match);
    }

    let mut entries = Vec::with_capacity(rooms.len());
    for room in rooms {
        let host_username = room.host.username.clone();
        let player_count = room.memberships.count() as usize;
        let active_match = active_by_room.get(&room.id);
        entries.push(RoomDirectoryEntry {
            id: room.id,
            code: room.code,
            host_username,
            player_count,
            selected_game: room.selected_game,
            selected_game_label: room.selected_game.label(),
            has_active_match: active_match.is_some(),
            active_match_game: active_match.map(|m| m.game),
            active_match_game_label: active_match.map(|m| m.game.label()),
        });
    }

    Ok(entries)
}

pub async fn load_members(room: &Room) -> laravel::Result<Vec<RoomMemberView>> {
    let rows = RoomMembership::query()
        .with(RoomMembership::player)
        .filter(RoomMembership::room_id.eq(room.id))
        .order_by(RoomMembership::joined_at.asc())
        .order_by(RoomMembership::id.asc())
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .map(|m| RoomMemberView {
            id: m.id,
            player_id: m.player_id,
            username: m.player.username.clone(),
            role: m.role,
            is_host: m.player_id == room.host_id,
            joined_at: m.joined_at.to_string(),
        })
        .collect())
}

pub async fn require_open_member_room(
    raw_code: &str,
    player_id: u64,
    forbidden_msg: &str,
) -> laravel::Result<(Room, RoomMembership)> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };
    let Some(membership) = room.membership_for(player_id).await? else {
        laravel::abort!(403, "{forbidden_msg}");
    };
    Ok((room, membership))
}

pub async fn require_managed_room(raw_code: &str, player: &Authenticated<Player>) -> laravel::Result<Room> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };
    player.authorize(RoomPolicy::manage, &room).await?;
    Ok(room)
}

pub async fn create(host_id: u64) -> laravel::Result<Room> {
    let (room, event) = db::transaction(async |_| {
        let code = Room::generate_unique_code().await?;
        let settings = RoomSettings::default();
        let room = create!(Room {
            code: &code,
            status: RoomStatus::Open,
            host_id,
            selected_game: GameKind::Wordy,
            settings,
        })
        .await?;

        let now = laravel::now().timestamp();
        create!(RoomMembership {
            room_id: room.id,
            player_id: host_id,
            role: RoomMembershipRole::Seated,
            joined_at: now,
        })
        .await?;

        let event = RoomUpdated {
            code: room.code.clone(),
            reason: "created".into(),
        };

        Ok::<_, laravel::Error>((room, event))
    })
    .await?;

    event.dispatch().await?;

    Ok(room)
}

pub async fn join(room: &Room, player_id: u64) -> laravel::Result<JoinOutcome> {
    let (outcome, event) = db::transaction(async |_| {
        if let Some(existing) = room.membership_for(player_id).await? {
            return Ok::<_, laravel::Error>((JoinOutcome::Joined(Box::new(existing)), None));
        }

        let active_match = room.active_match().await?;
        let role = match active_match.as_ref() {
            Some(game_match) => {
                let was_forfeited = Seat::query()
                    .filter(
                        Seat::match_id.eq(game_match.id)
                            & Seat::player_id.eq(player_id)
                            & Seat::status.eq(SeatStatus::Forfeited),
                    )
                    .exists()
                    .await?;
                if was_forfeited {
                    return Ok((JoinOutcome::BlockedByActiveForfeit, None));
                }

                let has_active_seat = Seat::query()
                    .filter(
                        Seat::match_id.eq(game_match.id)
                            & Seat::player_id.eq(player_id)
                            & Seat::status.eq(SeatStatus::Active),
                    )
                    .exists()
                    .await?;
                if has_active_seat {
                    RoomMembershipRole::Seated
                } else {
                    RoomMembershipRole::Spectator
                }
            }
            None => RoomMembershipRole::Seated,
        };

        let now = laravel::now().timestamp();
        let membership = create!(RoomMembership {
            room_id: room.id,
            player_id,
            role,
            joined_at: now,
        })
        .await?;

        let event = RoomUpdated {
            code: room.code.clone(),
            reason: "member_joined".into(),
        };

        Ok((JoinOutcome::Joined(Box::new(membership)), Some(event)))
    })
    .await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(outcome)
}

pub async fn enter(room: &Room, player_id: u64, is_partial_reload: bool) -> laravel::Result<EnterOutcome> {
    if let Some(existing) = room.membership_for(player_id).await? {
        let active_match = room.active_match().await?.map(Box::new);
        return Ok(EnterOutcome::Entered {
            membership: Box::new(existing),
            active_match,
        });
    }

    if is_partial_reload {
        return Ok(EnterOutcome::RedirectHome);
    }

    match join(room, player_id).await? {
        JoinOutcome::BlockedByActiveForfeit => Ok(EnterOutcome::RedirectHome),
        JoinOutcome::Joined(membership) => {
            let active_match = room.active_match().await?.map(Box::new);
            Ok(EnterOutcome::Entered {
                membership,
                active_match,
            })
        }
    }
}

pub async fn remove_player(room_id: u64, player_id: u64) -> laravel::Result<()> {
    let event = db::transaction(async |_| remove_player_in_tx(room_id, player_id).await).await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(())
}

pub(crate) async fn remove_player_in_tx(room_id: u64, player_id: u64) -> laravel::Result<Option<RoomUpdated>> {
    let Some(mut room_row) = Room::query()
        .filter(Room::id.eq(room_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(None);
    };

    let Some(membership) = RoomMembership::query()
        .filter(RoomMembership::room_id.eq(room_id) & RoomMembership::player_id.eq(player_id))
        .first()
        .await?
    else {
        return Ok(None);
    };

    let was_host = room_row.host_id == player_id;
    membership.delete().await?;

    let next_host = RoomMembership::query()
        .filter(RoomMembership::room_id.eq(room_id))
        .order_by(RoomMembership::joined_at.asc())
        .order_by(RoomMembership::id.asc())
        .first()
        .await?;

    let reason = match next_host {
        None => {
            update!(room_row {
                status: RoomStatus::Closed
            })
            .await?;
            "room_closed"
        }
        Some(successor) if was_host => {
            let new_host_id = successor.player_id;
            update!(room_row { host_id: new_host_id }).await?;
            "host_transferred"
        }
        Some(_) => "member_left",
    };

    Ok(Some(RoomUpdated {
        code: room_row.code,
        reason: reason.into(),
    }))
}

pub async fn update_settings(room: &mut Room, patch: &RoomSettingsPatch) -> laravel::Result<()> {
    let event = db::transaction(async |_| {
        apply_settings_in_tx(room, patch).await?;
        Ok::<_, laravel::Error>(RoomUpdated {
            code: room.code.clone(),
            reason: "settings_updated".into(),
        })
    })
    .await?;

    event.dispatch().await?;

    Ok(())
}

pub(crate) async fn apply_settings_in_tx(room: &mut Room, patch: &RoomSettingsPatch) -> laravel::Result<bool> {
    if !patch.has_updates() {
        return Ok(false);
    }

    let selected_game = patch.selected_game.unwrap_or(room.selected_game);
    let mut settings = room.settings.clone();

    if let Some(w) = &patch.wordy {
        if let Some(rack_size) = w.rack_size {
            settings.wordy.rack_size = rack_size;
        }
        if let Some(round_seconds) = w.round_seconds {
            settings.wordy.round_seconds = round_seconds;
        }
        if let Some(target_wins) = w.target_wins {
            settings.wordy.target_wins = target_wins;
        }
    }

    if let Some(p) = &patch.pusoy_dos {
        if let Some(flush_tiebreak) = p.flush_tiebreak {
            settings.pusoy_dos.flush_tiebreak = flush_tiebreak;
        }
        if let Some(straight_order) = p.straight_order {
            settings.pusoy_dos.straight_order = straight_order;
        }
        if let Some(bombs_enabled) = p.bombs_enabled {
            settings.pusoy_dos.bombs_enabled = bombs_enabled;
        }
        if let Some(end_mode) = p.end_mode {
            settings.pusoy_dos.end_mode = end_mode;
        }
    }

    if let Some(t) = &patch.tongits
        && let Some(jackpot_mode) = t.jackpot_mode
    {
        settings.tongits.jackpot_mode = jackpot_mode;
    }

    update!(room {
        selected_game,
        settings
    })
    .await?;

    Ok(true)
}
