use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::events::RoomUpdated;
use crate::http::handlers::{rooms, welcome};
use crate::models::{Player, Room, RoomMembership, RoomStatus};

#[laravel::input]
#[validate(authenticated)]
pub struct JoinRoom {
    #[validate(required, max_length(16))]
    pub code: String,
}

pub async fn store(player: Authenticated<Player>, Valid(form): Valid<JoinRoom>) -> laravel::Result<Redirect> {
    let normalized = Room::normalize_code(&form.code);
    let Some(room) = Room::find_open_by_code(&normalized).await? else {
        invalid!(code => "That room code was not found or is closed.");
    };

    rooms::ensure_membership(&room, player.id).await?;

    Ok(redirect!(rooms::show, room.code))
}

pub async fn destroy(Params(raw_code): Params<String>, player: Authenticated<Player>) -> laravel::Result<Redirect> {
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        return Ok(redirect!(welcome::show));
    };

    remove_member(&room, player.id).await?;

    Ok(redirect!(welcome::show))
}

pub async fn remove_member(room: &Room, player_id: u64) -> laravel::Result<()> {
    let room_id = room.id;
    let room_code = room.code.clone();
    let was_host = room.host_id == player_id;

    db::transaction(async |_| {
        let Some(membership) = RoomMembership::query()
            .filter(RoomMembership::room_id.eq(room_id) & RoomMembership::player_id.eq(player_id))
            .first()
            .await?
        else {
            return Ok::<_, laravel::Error>(());
        };

        membership.delete().await?;

        let next_host = RoomMembership::query()
            .filter(RoomMembership::room_id.eq(room_id))
            .order_by(RoomMembership::joined_at.asc())
            .order_by(RoomMembership::id.asc())
            .first()
            .await?;

        let Some(mut room_row) = Room::find(room_id).await? else {
            return Ok(());
        };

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

        RoomUpdated {
            code: room_code,
            reason: reason.into(),
        }
        .dispatch()
        .await?;

        Ok(())
    })
    .await
}
