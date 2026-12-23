use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions;
use crate::http::handlers::admin_players;
use crate::models::{Player, PlayerPolicy};

#[laravel::input]
#[validate(authorize(PlayerPolicy::ban, route))]
pub struct StorePlayerBan {
    #[validate(max_length(255))]
    pub reason: Option<String>,
}

pub async fn store(
    Authenticated(actor): Authenticated<Player>,
    player: Player,
    Valid(form): Valid<StorePlayerBan>,
) -> laravel::Result<Redirect> {
    actions::players::ban(&actor, player, form.reason).await?;

    Ok(redirect!(admin_players::index).with("status", "Player banned."))
}

pub async fn destroy(Authenticated(actor): Authenticated<Player>, player: Player) -> laravel::Result<Redirect> {
    actor.authorize(PlayerPolicy::unban, &player).await?;

    actions::players::unban(player).await?;

    Ok(redirect!(admin_players::index).with("status", "Player unbanned."))
}
