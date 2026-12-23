use app::models::{Player, Room, RoomMembership, RoomMembershipRole};
use laravel::model::create;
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

#[laravel::test]
async fn room_presence_and_private_channels_authorize_only_members() -> laravel::Result<()> {
    let app = reverb_app();
    let (host, member, outsider, room) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let member = Player::factory().create().await?;
            let outsider = Player::factory().create().await?;
            let room = Room::factory().for_(Room::host, &host).create().await?;
            create!(RoomMembership {
                room_id: room.id,
                player_id: host.id,
                role: RoomMembershipRole::Seated,
                joined_at: laravel::now().timestamp(),
            })
            .await?;
            create!(RoomMembership {
                room_id: room.id,
                player_id: member.id,
                role: RoomMembershipRole::Spectator,
                joined_at: laravel::now().timestamp(),
            })
            .await?;
            Ok::<_, laravel::Error>((host, member, outsider, room))
        })
        .await?;

    let presence = format!("presence-rooms.{}", room.code);
    let private_room = format!("private-rooms.{}", room.code);
    let private_member = format!("private-rooms.{}.players.{}", room.code, member.id);

    // Guests denied on all room channels
    for channel_name in [&presence, &private_room, &private_member] {
        app.post("/broadcasting/auth")
            .json(json!({ "socket_id": "1234.5678", "channel_name": channel_name }))
            .await
            .assert_forbidden();
    }

    // Outsiders denied on all room channels
    for channel_name in [&presence, &private_room, &private_member] {
        app.post("/broadcasting/auth")
            .acting_as(&outsider)
            .json(json!({ "socket_id": "1234.5678", "channel_name": channel_name }))
            .await
            .assert_forbidden();
    }

    // Member authorized on presence + private room + own private room-player channel
    let auth_res = app
        .post("/broadcasting/auth")
        .acting_as(&member)
        .json(json!({ "socket_id": "1234.5678", "channel_name": presence }))
        .await;
    auth_res.assert_ok();
    let payload: serde_json::Value = auth_res.json();
    let channel_data: serde_json::Value =
        serde_json::from_str(payload["channel_data"].as_str().expect("channel_data")).expect("valid channel_data json");
    assert_eq!(channel_data["user_info"]["id"], member.id);
    assert_eq!(channel_data["user_info"]["username"], member.username);
    assert_eq!(channel_data["user_info"]["role"], "spectator");

    app.post("/broadcasting/auth")
        .acting_as(&member)
        .json(json!({ "socket_id": "1234.5678", "channel_name": private_room }))
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .acting_as(&member)
        .json(json!({ "socket_id": "1234.5678", "channel_name": private_member }))
        .await
        .assert_ok();

    // Host cannot spy on another member's private room-player channel
    app.post("/broadcasting/auth")
        .acting_as(&host)
        .json(json!({ "socket_id": "1234.5678", "channel_name": private_member }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn banned_players_cannot_authorize_any_broadcast_channels() -> laravel::Result<()> {
    let app = reverb_app();
    let (banned, room) = app
        .scope(async || {
            let banned = Player::factory().banned().create().await?;
            let room = Room::factory().for_(Room::host, &banned).create().await?;
            create!(RoomMembership {
                room_id: room.id,
                player_id: banned.id,
                role: RoomMembershipRole::Seated,
                joined_at: laravel::now().timestamp(),
            })
            .await?;
            Ok::<_, laravel::Error>((banned, room))
        })
        .await?;

    let channels = [
        format!("private-players.{}", banned.id),
        format!("presence-rooms.{}", room.code),
        format!("private-rooms.{}", room.code),
        format!("private-rooms.{}.players.{}", room.code, banned.id),
    ];

    for channel_name in channels {
        app.post("/broadcasting/auth")
            .acting_as(&banned)
            .json(json!({ "socket_id": "1234.5678", "channel_name": channel_name }))
            .await
            .assert_forbidden();
    }

    Ok(())
}
