use app::events::RoomMessageSent;
use app::models::{Player, Room};
use laravel::broadcast;
use laravel::testing::prelude::*;

async fn create_open_room(app: &Application, host: &Player) -> String {
    app.post("/rooms")
        .acting_as(host)
        .await
        .header("location")
        .expect("POST /rooms should redirect")
        .rsplit('/')
        .next()
        .expect("room code in redirect")
        .to_string()
}

#[laravel::test]
async fn seated_player_and_spectator_can_send_and_read_room_messages_with_immediate_broadcast(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, p2, spectator) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            let spectator = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2, spectator))
        })
        .await?;

    let code = create_open_room(&app, &host).await;
    app.get(format!("/rooms/{code}")).acting_as(&p2).await.assert_ok();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    app.get(format!("/rooms/{code}"))
        .acting_as(&spectator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("myRole", "spectator");

    let send_res = app
        .post(format!("/rooms/{code}/messages"))
        .acting_as(&p2)
        .json(json!({ "body": "  glhf everyone!  " }))
        .await;
    send_res.assert_created();
    let sent_body: serde_json::Value = send_res.json();
    assert_eq!(sent_body["message"]["body"], "glhf everyone!");
    assert_eq!(sent_body["message"]["username"], p2.username);
    assert_eq!(sent_body["message"]["playerId"], p2.id);

    broadcasts.assert_broadcasted_where::<RoomMessageSent>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["code"] == code
            && event.payload["message"]["body"] == "glhf everyone!"
            && event.payload["message"]["username"] == p2.username
            && event.payload["message"]["playerId"] == p2.id
    });

    app.post(format!("/rooms/{code}/messages"))
        .acting_as(&spectator)
        .json(json!({ "body": "watching from the sidelines" }))
        .await
        .assert_created();

    broadcasts.assert_broadcasted_where::<RoomMessageSent>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["message"]["body"] == "watching from the sidelines"
            && event.payload["message"]["username"] == spectator.username
            && event.payload["message"]["playerId"] == spectator.id
    });

    let list_res = app.get(format!("/rooms/{code}/messages")).acting_as(&spectator).await;
    list_res.assert_ok();
    let listed: serde_json::Value = list_res.json();
    let messages = listed["messages"].as_array().expect("messages array");
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["body"], "glhf everyone!");
    assert_eq!(messages[0]["username"], p2.username);
    assert_eq!(messages[1]["body"], "watching from the sidelines");
    assert_eq!(messages[1]["username"], spectator.username);

    let room = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    assert_eq!(room.code, code);

    Ok(())
}

#[laravel::test]
async fn guests_and_non_members_cannot_read_or_send_room_messages(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, outsider) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let outsider = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, outsider))
        })
        .await?;

    let code = create_open_room(&app, &host).await;

    app.get(format!("/rooms/{code}/messages"))
        .await
        .assert_redirect_to("/login");
    app.post(format!("/rooms/{code}/messages"))
        .json(json!({ "body": "guest hi" }))
        .await
        .assert_unauthorized();

    app.get(format!("/rooms/{code}/messages"))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.post(format!("/rooms/{code}/messages"))
        .acting_as(&outsider)
        .json(json!({ "body": "snooping" }))
        .await
        .assert_forbidden();

    broadcasts.assert_not_broadcasted::<RoomMessageSent>();

    let listed: serde_json::Value = app
        .get(format!("/rooms/{code}/messages"))
        .acting_as(&host)
        .await
        .assert_ok()
        .json();
    assert_eq!(listed["messages"].as_array().expect("messages array").len(), 0);

    Ok(())
}

#[laravel::test]
async fn closed_room_blocks_reading_and_sending_messages(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let host = app.scope(async || Player::factory().create().await).await?;
    let code = create_open_room(&app, &host).await;

    app.post(format!("/rooms/{code}/messages"))
        .acting_as(&host)
        .json(json!({ "body": "before close" }))
        .await
        .assert_created();

    app.delete(format!("/rooms/{code}/membership"))
        .acting_as(&host)
        .await
        .assert_redirect_to("/");

    broadcasts.assert_broadcasted_times::<RoomMessageSent>(1);

    app.get(format!("/rooms/{code}/messages"))
        .acting_as(&host)
        .await
        .assert_not_found();

    app.post(format!("/rooms/{code}/messages"))
        .acting_as(&host)
        .json(json!({ "body": "after close" }))
        .await
        .assert_not_found();

    broadcasts.assert_broadcasted_times::<RoomMessageSent>(1);

    Ok(())
}

#[laravel::test]
async fn empty_whitespace_and_overly_long_messages_are_rejected(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let host = app.scope(async || Player::factory().create().await).await?;
    let code = create_open_room(&app, &host).await;

    let too_long = "a".repeat(501);
    for invalid_body in ["", "   ", "\t\n  ", too_long.as_str()] {
        let res = app
            .post(format!("/rooms/{code}/messages"))
            .acting_as(&host)
            .json(json!({ "body": invalid_body }))
            .await;
        res.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        let payload: serde_json::Value = res.json();
        assert!(
            payload["errors"]["body"].is_array(),
            "expected body validation error for {invalid_body:?}, got {payload}"
        );
    }

    broadcasts.assert_not_broadcasted::<RoomMessageSent>();

    let exact_max = "b".repeat(500);
    app.post(format!("/rooms/{code}/messages"))
        .acting_as(&host)
        .json(json!({ "body": exact_max }))
        .await
        .assert_created();

    broadcasts.assert_broadcasted_times::<RoomMessageSent>(1);

    Ok(())
}

#[laravel::test]
async fn room_page_loads_persisted_chat_history_scoped_to_each_room(app: Application) -> laravel::Result<()> {
    let (host_a, host_b) = app
        .scope(async || {
            let host_a = Player::factory().create().await?;
            let host_b = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host_a, host_b))
        })
        .await?;

    let room_a = create_open_room(&app, &host_a).await;
    let room_b = create_open_room(&app, &host_b).await;

    app.post(format!("/rooms/{room_a}/messages"))
        .acting_as(&host_a)
        .json(json!({ "body": "only in room A" }))
        .await
        .assert_created();

    app.post(format!("/rooms/{room_b}/messages"))
        .acting_as(&host_b)
        .json(json!({ "body": "only in room B" }))
        .await
        .assert_created();

    app.get(format!("/rooms/{room_a}"))
        .acting_as(&host_a)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .has_count("messages", 1)
        .first("messages", |msg| {
            msg.equals("body", "only in room A")
                .equals("username", &host_a.username)
                .equals("playerId", host_a.id)
                .etc()
        });

    app.get(format!("/rooms/{room_b}"))
        .acting_as(&host_b)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .has_count("messages", 1)
        .first("messages", |msg| {
            msg.equals("body", "only in room B")
                .equals("username", &host_b.username)
                .equals("playerId", host_b.id)
                .etc()
        });

    Ok(())
}
