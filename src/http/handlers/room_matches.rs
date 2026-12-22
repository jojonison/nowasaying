use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::matches;
use crate::games::cards::DeckShuffler;
use crate::games::wordy::RackGenerator;
use crate::http::handlers::rooms;
use crate::http::inputs::UpdateRoomSettings;
use crate::models::Player;

pub async fn store(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    shuffler: Inject<dyn DeckShuffler>,
    rack_generator: Inject<dyn RackGenerator>,
    Valid(form): Valid<UpdateRoomSettings>,
) -> laravel::Result<Redirect> {
    let patch = form.into_patch();
    let room_code = matches::launch(&raw_code, &player, &patch, &*shuffler, &*rack_generator).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn abort(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room_code = matches::abort(&raw_code, match_id, &player).await?;

    Ok(redirect!(rooms::show, room_code))
}
