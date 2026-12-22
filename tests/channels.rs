use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_authorize_the_starter_private_channel() {
    let app = app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "test-app"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
        ])
        .create();

    let response = app
        .post("/broadcasting/auth")
        .json(json!({
            "socket_id": "1234.5678",
            "channel_name": "private-example-channel",
        }))
        .await;

    response.assert_forbidden();
}
