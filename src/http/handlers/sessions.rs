use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::validation::invalid;

use crate::http::handlers::welcome;
use crate::models::Player;

#[laravel::input]
#[validate(anyone)]
pub struct StoreSession {
    #[transform(lowercase)]
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("Auth/Login", props! {})
}

pub async fn store(auth: Auth<Player>, Valid(form): Valid<StoreSession>) -> laravel::Result<Redirect> {
    let player = auth
        .attempt(&form.username, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(5))
        .await?;

    if player.is_banned() {
        let notice = player.ban_notice();
        auth.logout().await?;
        invalid!(username => notice);
    }

    Ok(Redirect::intended(welcome::show, ()))
}

pub async fn destroy(auth: Auth<Player>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
