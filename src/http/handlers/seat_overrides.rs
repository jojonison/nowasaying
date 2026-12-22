use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::matches;
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::http::handlers::rooms;
use crate::models::Player;

#[laravel::input]
#[validate(authenticated)]
pub struct ForfeitSeatInput {
    #[serde(default)]
    pub kick: bool,
}

pub async fn skip(
    Params((raw_code, seat_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room_code = matches::skip_seat(&raw_code, seat_id, &player).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn forfeit(
    Params((raw_code, seat_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    rack_generator: Inject<dyn RackGenerator>,
    Valid(form): Valid<ForfeitSeatInput>,
) -> laravel::Result<Redirect> {
    let room_code = matches::forfeit_seat(&raw_code, seat_id, &player, form.kick, &*wordlist, &*rack_generator).await?;

    Ok(redirect!(rooms::show, room_code))
}
