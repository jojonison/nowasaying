use laravel::db::seeder;
use laravel::model::create;

use crate::models::Player;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(Player::factory() {
        username: "player1",
    })
    .await?;

    Ok(())
}
