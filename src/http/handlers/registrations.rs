use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::welcome;
use crate::models::Player;

#[laravel::input(fills = Player)]
#[validate(anyone)]
pub struct StoreRegistration {
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(24), ascii, alpha_dash, unique(Player::username))]
    pub username: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn create() -> Page {
    inertia::render("Auth/Register", props! {})
}

pub async fn store(auth: Auth<Player>, Valid(form): Valid<StoreRegistration>) -> laravel::Result<Redirect> {
    let player = create!(Player { ..form }).await?;

    laravel::event::dispatch(Registered { user: player.clone() }).await?;
    auth.login(&player).await?;

    Ok(redirect!(welcome::show))
}
