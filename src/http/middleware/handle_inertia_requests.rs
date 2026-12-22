use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::{Player, PlayerSummary};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let player: Option<Player> = request.user().await?;

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => props! {
                player => player.as_ref().map(PlayerSummary::from),
            },
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
