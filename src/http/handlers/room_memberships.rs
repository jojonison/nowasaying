use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::rooms::{self, JoinOutcome};
use crate::http::handlers::{rooms as rooms_handler, welcome};
use crate::models::{Player, Room};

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

    match rooms::join(&room, player.id).await? {
        JoinOutcome::Joined(_) => Ok(redirect!(rooms_handler::show, room.code)),
        JoinOutcome::BlockedByActiveForfeit => {
            invalid!(code => "You were removed from the active match. You can rejoin once it ends.");
        }
    }
}

pub async fn destroy(Params(raw_code): Params<String>, player: Authenticated<Player>) -> laravel::Result<Redirect> {
    let Some(room) = Room::find_open_by_code(&raw_code).await? else {
        return Ok(redirect!(welcome::show));
    };

    rooms::remove_player(room.id, player.id).await?;

    Ok(redirect!(welcome::show))
}
