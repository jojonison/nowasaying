use laravel::auth::RememberToken;
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::model::update;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::actions::rooms;
use crate::models::{Player, PlayerRole, RoomMembership, RoomStatus};

pub async fn active_admin_count() -> laravel::Result<u64> {
    Player::query()
        .filter(Player::role.eq(PlayerRole::Admin) & Player::banned_at.is_null())
        .count()
        .await
}

pub async fn update_as_admin(
    actor: &Player,
    target: Player,
    username: String,
    role: PlayerRole,
    new_password: Option<Password>,
) -> laravel::Result<Player> {
    if actor.id == target.id && role != PlayerRole::Admin {
        invalid!(role => "You cannot demote your own account.");
    }

    let (updated, should_clear_sessions) = db::transaction(async |_| {
        let mut target = Player::query()
            .filter(Player::id.eq(target.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if target.is_active_admin() && role != PlayerRole::Admin {
            let remaining = active_admin_count().await?;
            if remaining <= 1 {
                invalid!(role => "You cannot demote the last active admin.");
            }
        }

        let mut should_clear_sessions = false;
        if let Some(password) = new_password {
            update!(target {
                username,
                role,
                password: &password,
                remember_token: None::<RememberToken>,
            })
            .await?;
            should_clear_sessions = true;
        } else {
            update!(target { username, role }).await?;
        }

        if should_clear_sessions {
            delete_sessions(target.id).await?;
        }

        Ok::<_, laravel::Error>((target, should_clear_sessions))
    })
    .await?;

    let _ = should_clear_sessions;
    Ok(updated)
}

pub async fn ban(actor: &Player, target: Player, reason: Option<String>) -> laravel::Result<Player> {
    if actor.id == target.id {
        laravel::abort!(403, "You cannot ban your own account.");
    }

    let normalized_reason = reason.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    let (banned, events) = db::transaction(async |_| {
        let mut target = Player::query()
            .filter(Player::id.eq(target.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if target.is_active_admin() && active_admin_count().await? <= 1 {
            invalid!(reason => "You cannot ban the last active admin.");
        }

        update!(target {
            banned_at: Some(laravel::now()),
            ban_reason: normalized_reason,
            remember_token: None::<RememberToken>,
        })
        .await?;

        delete_sessions(target.id).await?;

        let memberships = RoomMembership::query()
            .with(RoomMembership::room)
            .filter(RoomMembership::player_id.eq(target.id))
            .get()
            .await?;

        let mut events = Vec::new();
        for membership in memberships {
            if membership.room.status == RoomStatus::Open
                && let Some(event) = rooms::remove_player_in_tx(membership.room_id, target.id).await?
            {
                events.push(event);
            }
        }

        Ok::<_, laravel::Error>((target, events))
    })
    .await?;

    for event in events {
        event.dispatch().await?;
    }

    Ok(banned)
}

pub async fn unban(mut target: Player) -> laravel::Result<Player> {
    update!(target {
        banned_at: None::<Timestamp>,
        ban_reason: None::<String>,
    })
    .await?;

    Ok(target)
}

async fn delete_sessions(player_id: u64) -> laravel::Result<()> {
    db::table("sessions")
        .filter(col("user_id").eq(player_id as i64))
        .delete()
        .await?;

    Ok(())
}
