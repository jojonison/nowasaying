use laravel::auth::Authenticated;
use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::Player;

pub fn routes(channel: &mut Channels) {
    channel.private("players.{player}", player_channel);
}

async fn player_channel(Params(player_id): Params<u64>, player: Authenticated<Player>) -> bool {
    player.id == player_id
}
