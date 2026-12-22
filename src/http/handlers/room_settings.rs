use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::rooms;
use crate::http::handlers::rooms as rooms_handler;
use crate::http::inputs::UpdateRoomSettings;
use crate::models::Player;

pub async fn update(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    Valid(form): Valid<UpdateRoomSettings>,
) -> laravel::Result<Redirect> {
    let mut room = rooms::require_managed_room(&raw_code, &player).await?;
    let patch = form.into_patch();
    rooms::update_settings(&mut room, &patch).await?;

    Ok(redirect!(rooms_handler::show, room.code))
}
