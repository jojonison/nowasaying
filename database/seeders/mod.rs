use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Player, PlayerRole};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    Player::first_or_create(
        Player::username.eq("admin"),
        create!(Player {
            role: PlayerRole::Admin,
            password: "password",
            ..
        }),
    )
    .await?;

    Player::first_or_create(
        Player::username.eq("testuser1"),
        create!(Player {
            role: PlayerRole::Player,
            password: "password",
            ..
        }),
    )
    .await?;

    Player::first_or_create(
        Player::username.eq("testuser2"),
        create!(Player {
            role: PlayerRole::Player,
            password: "password",
            ..
        }),
    )
    .await?;

    Ok(())
}
