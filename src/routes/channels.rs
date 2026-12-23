use laravel::auth::Authenticated;
use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Player, Room};

pub fn routes(channel: &mut Channels) {
    channel.private("players.{player}", player_channel);
    channel.presence("rooms.{code}", room_presence);
    channel.private("rooms.{code}", room_private);
    channel.private("rooms.{code}.players.{player}", room_player_private);
}

async fn player_channel(Params(player_id): Params<u64>, player: Authenticated<Player>) -> bool {
    !player.is_banned() && player.id == player_id
}

async fn room_presence(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
) -> laravel::Result<Option<Member>> {
    if player.is_banned() {
        return Ok(None);
    }
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        return Ok(None);
    };
    let Some(membership) = room.membership_for(player.id).await? else {
        return Ok(None);
    };

    Ok(Some(Member::new(
        player.id.to_string(),
        json!({
            "id": player.id,
            "username": player.username,
            "role": membership.role,
        }),
    )?))
}

async fn room_private(Params(raw_code): Params<String>, player: Authenticated<Player>) -> laravel::Result<bool> {
    if player.is_banned() {
        return Ok(false);
    }
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        return Ok(false);
    };
    room.is_member(player.id).await
}

async fn room_player_private(
    Params((raw_code, target_player_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<bool> {
    if player.is_banned() || player.id != target_player_id {
        return Ok(false);
    }
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        return Ok(false);
    };
    room.is_member(player.id).await
}
