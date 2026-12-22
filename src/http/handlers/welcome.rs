use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::actions::rooms;
use crate::models::Player;

#[laravel::auth::page(home)]
pub async fn show(player: Option<Authenticated<Player>>) -> laravel::Result<Page> {
    let open_rooms = if player.is_some() {
        rooms::open_directory().await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Welcome",
        props! {
            laravelVersion => laravel::VERSION,
            openRooms => open_rooms,
        },
    ))
}
