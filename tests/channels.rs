use app::models::Player;
use laravel::testing::prelude::*;

fn reverb_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "test-app"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
        ])
        .create()
}

#[laravel::test]
async fn guests_cannot_authorize_a_private_player_channel() -> laravel::Result<()> {
    let app = reverb_app();
    let player = app.scope(async || Player::factory().create().await).await?;

    let response = app
        .post("/broadcasting/auth")
        .json(json!({
            "socket_id": "1234.5678",
            "channel_name": format!("private-players.{}", player.id),
        }))
        .await;

    response.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_authorize_a_presence_channel() {
    let app = reverb_app();

    let response = app
        .post("/broadcasting/auth")
        .json(json!({
            "socket_id": "1234.5678",
            "channel_name": "presence-lobby",
        }))
        .await;

    response.assert_forbidden();
}

#[laravel::test]
async fn players_can_only_authorize_their_own_private_channel() -> laravel::Result<()> {
    let app = reverb_app();
    let (owner, other) = app
        .scope(async || {
            let owner = Player::factory().create().await?;
            let other = Player::factory().create().await?;
            Ok::<_, laravel::Error>((owner, other))
        })
        .await?;

    app.post("/broadcasting/auth")
        .acting_as(&other)
        .json(json!({
            "socket_id": "1234.5678",
            "channel_name": format!("private-players.{}", owner.id),
        }))
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth")
        .acting_as(&owner)
        .json(json!({
            "socket_id": "1234.5678",
            "channel_name": format!("private-players.{}", owner.id),
        }))
        .await
        .assert_ok();

    Ok(())
}
