use app::events::{MatchUpdated, RoomUpdated};
use app::models::{
    EndMode, FlushTiebreak, GameKind, GameMatch, MatchStatus, Player, Room, RoomMembership, RoomMembershipRole,
    RoomStatus, SeatOutcome, SeatStatus, StraightOrder,
};
use laravel::broadcast;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_create_or_view_rooms(app: Application) -> laravel::Result<()> {
    let host = app.scope(async || Player::factory().create().await).await?;
    let room = app
        .scope(async || Room::factory().for_(Room::host, &host).create().await)
        .await?;

    app.post("/rooms").await.assert_redirect_to("/login");
    app.get(format!("/rooms/{}", room.code))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn creating_a_room_assigns_short_code_seats_host_and_renders_qr_svg(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let host = app.scope(async || Player::factory().create().await).await?;

    let create_res = app.post("/rooms").acting_as(&host).await;
    let location = create_res
        .header("location")
        .expect("POST /rooms should redirect to room page")
        .to_string();
    assert!(location.contains("/rooms/"), "unexpected redirect: {location}");
    let code = location.rsplit('/').next().expect("room code in redirect").to_string();
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));

    broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["code"] == code
            && event.payload["reason"] == "created"
    });

    let room = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    assert_eq!(room.host_id, host.id);
    assert_eq!(room.status, RoomStatus::Open);
    assert_eq!(room.selected_game, GameKind::Wordy);

    let membership = app
        .scope(async || {
            RoomMembership::query()
                .filter(RoomMembership::room_id.eq(room.id) & RoomMembership::player_id.eq(host.id))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(membership.role, RoomMembershipRole::Seated);

    let show_res = app.get(&location).acting_as(&host).await;
    show_res.assert_ok();
    show_res
        .assert_inertia()
        .component("Rooms/Show")
        .has("room")
        .satisfies("qrSvg", |svg: String| svg.contains("<svg"))
        .satisfies("roomUrl", |url: String| url.ends_with(&format!("/rooms/{code}")));

    Ok(())
}

#[laravel::test]
async fn home_directory_lists_open_rooms_and_hides_closed_rooms(app: Application) -> laravel::Result<()> {
    let (host, player_b) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let player_b = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, player_b))
        })
        .await?;

    let open_res = app.post("/rooms").acting_as(&host).await;
    let open_code = open_res
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    app.scope(async || {
        let mut closed = Room::factory().for_(Room::host, &host).create().await?;
        laravel::model::update!(closed {
            status: RoomStatus::Closed
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.get("/")
        .acting_as(&player_b)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .has_count("openRooms", 1)
        .first("openRooms", |room| {
            room.equals("code", &open_code)
                .equals("hostUsername", &host.username)
                .equals("playerCount", 1)
                .equals("selectedGame", "wordy")
                .equals("hasActiveMatch", false)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn joining_by_short_code_is_case_insensitive_and_rejects_invalid_or_closed_codes(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, joiner) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let joiner = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, joiner))
        })
        .await?;

    let create_res = app.post("/rooms").acting_as(&host).await;
    let code = create_res
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    let closed_room = app
        .scope(async || {
            let mut r = Room::factory().for_(Room::host, &host).create().await?;
            laravel::model::update!(r {
                status: RoomStatus::Closed
            })
            .await?;
            Ok::<_, laravel::Error>(r)
        })
        .await?;

    app.post("/rooms/join")
        .acting_as(&joiner)
        .from("/")
        .form([("code", "NOPE99")])
        .await
        .assert_redirect_to("/")
        .assert_redirect_back_with_errors(&["code"]);

    app.post("/rooms/join")
        .acting_as(&joiner)
        .from("/")
        .form([("code", closed_room.code.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_redirect_back_with_errors(&["code"]);

    let join_res = app
        .post("/rooms/join")
        .acting_as(&joiner)
        .from("/")
        .form([("code", format!("  {}  ", code.to_ascii_lowercase()))])
        .await;
    join_res
        .assert_redirect()
        .header("location")
        .filter(|loc| loc.ends_with(&format!("/rooms/{code}")))
        .expect("should redirect to normalized room URL");

    broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["code"] == code
            && event.payload["reason"] == "member_joined"
    });

    Ok(())
}

#[laravel::test]
async fn only_host_can_update_selected_game_and_settings(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, guest) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let guest = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, guest))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    app.get(format!("/rooms/{code}")).acting_as(&guest).await.assert_ok();

    app.patch(format!("/rooms/{code}/settings"))
        .acting_as(&guest)
        .json(json!({
            "selected_game": "pusoy_dos",
        }))
        .await
        .assert_forbidden();

    app.patch(format!("/rooms/{code}/settings"))
        .acting_as(&host)
        .from(&format!("/rooms/{code}"))
        .json(json!({
            "selected_game": "pusoy_dos",
            "settings": {
                "wordy": { "rack_size": 19, "round_seconds": 15, "target_wins": 5 },
                "pusoy_dos": {
                    "flush_tiebreak": "suit_first",
                    "straight_order": "ace_low",
                    "bombs_enabled": true,
                    "end_mode": "play_to_last"
                },
                "tongits": { "jackpot_mode": true }
            }
        }))
        .await
        .assert_redirect();

    let updated = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    assert_eq!(updated.selected_game, GameKind::PusoyDos);
    assert_eq!(updated.settings.wordy.rack_size, 19);
    assert_eq!(updated.settings.wordy.round_seconds, 15);
    assert_eq!(updated.settings.wordy.target_wins, 5);
    assert_eq!(updated.settings.pusoy_dos.flush_tiebreak, FlushTiebreak::SuitFirst);
    assert_eq!(updated.settings.pusoy_dos.straight_order, StraightOrder::AceLow);
    assert!(updated.settings.pusoy_dos.bombs_enabled);
    assert_eq!(updated.settings.pusoy_dos.end_mode, EndMode::PlayToLast);
    assert!(updated.settings.tongits.jackpot_mode);

    broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "settings_updated"
    });

    Ok(())
}

#[laravel::test]
async fn leaving_transfers_host_to_longest_present_player_and_closes_when_empty(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, second, third) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let second = Player::factory().create().await?;
            let third = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, second, third))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    app.travel(5.seconds());
    app.get(format!("/rooms/{code}")).acting_as(&second).await.assert_ok();

    app.travel(5.seconds());
    app.get(format!("/rooms/{code}")).acting_as(&third).await.assert_ok();

    app.delete(format!("/rooms/{code}/membership"))
        .acting_as(&host)
        .await
        .assert_redirect_to("/");

    let room = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    assert_eq!(room.host_id, second.id);
    assert_eq!(room.status, RoomStatus::Open);

    broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "host_transferred"
    });

    app.delete(format!("/rooms/{code}/membership"))
        .acting_as(&second)
        .await
        .assert_redirect_to("/");

    app.delete(format!("/rooms/{code}/membership"))
        .acting_as(&third)
        .await
        .assert_redirect_to("/");

    let closed_room = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    assert_eq!(closed_room.status, RoomStatus::Closed);

    broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "room_closed"
    });

    app.get("/")
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .has_count("openRooms", 0);

    Ok(())
}

#[laravel::test]
async fn spectators_join_active_match_with_public_state_only_and_auto_seat_next_match(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, p2, latecomer) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            let latecomer = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2, latecomer))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    app.get(format!("/rooms/{code}")).acting_as(&p2).await.assert_ok();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&p2)
        .await
        .assert_forbidden();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    let first_match = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            room.active_match()
                .await?
                .ok_or_else(|| laravel::Error::msg("missing active match"))
        })
        .await?;

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["match_id"] == first_match.id
            && event.payload["reason"] == "launched"
    });

    let p2_res = app.get(format!("/rooms/{code}")).acting_as(&p2).await;
    p2_res
        .assert_ok()
        .assert_inertia()
        .equals("myRole", "seated")
        .has("mySeatId")
        .equals("activeMatch.game", "wordy")
        .scope("activeMatch.state", |s| {
            s.equals("phase", "playing")
                .missing("private")
                .missing("hands")
                .missing("submissions")
                .etc()
        });

    let spec_res = app.get(format!("/rooms/{code}")).acting_as(&latecomer).await;
    spec_res
        .assert_ok()
        .assert_inertia()
        .equals("myRole", "spectator")
        .equals("mySeatId", serde_json::Value::Null)
        .equals("activeMatch.mySubmission", serde_json::Value::Null)
        .scope("activeMatch.state", |s| {
            s.equals("phase", "playing")
                .missing("private")
                .missing("hands")
                .missing("submissions")
                .etc()
        });

    app.scope(async || {
        let mut m = GameMatch::find_or_fail(first_match.id).await?;
        laravel::model::update!(m {
            status: MatchStatus::Completed,
            ended_at: Some(laravel::now().timestamp()),
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    app.get(format!("/rooms/{code}"))
        .acting_as(&latecomer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("myRole", "seated")
        .satisfies("mySeatId", |id: Option<u64>| id.is_some())
        .has_count("activeMatch.seats", 3);

    Ok(())
}

#[laravel::test]
async fn host_can_force_skip_forfeit_seat_and_abort_active_match(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (host, p2, p3) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            let p3 = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2, p3))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    for player in [&p2, &p3] {
        app.travel(2.seconds());
        app.get(format!("/rooms/{code}")).acting_as(player).await.assert_ok();
    }

    app.patch(format!("/rooms/{code}/settings"))
        .acting_as(&host)
        .json(serde_json::json!({ "selected_game": "pusoy_dos" }))
        .await
        .assert_redirect();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    let (match_id, seats, initial_turn_seat_id) = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            let m = room.active_match().await?.expect("active match");
            let seats = m.seats_in_order().await?;
            let current = m.current_seat_id.expect("current turn seat");
            Ok::<_, laravel::Error>((m.id, seats, current))
        })
        .await?;
    assert_eq!(seats.len(), 3);
    let initial_idx = seats
        .iter()
        .position(|s| s.id == initial_turn_seat_id)
        .expect("initial turn seat index");
    let second_seat = &seats[(initial_idx + 1) % seats.len()];
    let third_seat = &seats[(initial_idx + 2) % seats.len()];

    app.post(format!("/rooms/{code}/seats/{}/skip", seats[initial_idx].id))
        .acting_as(&p2)
        .await
        .assert_forbidden();

    app.post(format!("/rooms/{code}/seats/{}/forfeit", second_seat.id))
        .acting_as(&p2)
        .await
        .assert_forbidden();

    app.post(format!("/rooms/{code}/matches/{match_id}/abort"))
        .acting_as(&p2)
        .await
        .assert_forbidden();

    app.post(format!("/rooms/{code}/seats/{}/skip", seats[initial_idx].id))
        .acting_as(&host)
        .await
        .assert_redirect();

    let after_skip = app.scope(async || GameMatch::find_or_fail(match_id).await).await?;
    assert_eq!(after_skip.current_seat_id, Some(second_seat.id));

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "seat_skipped"
    });

    app.post(format!("/rooms/{code}/seats/{}/forfeit", second_seat.id))
        .acting_as(&host)
        .await
        .assert_redirect();

    let (after_forfeit, forfeited_seat) = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            let s = app::models::Seat::find_or_fail(second_seat.id).await?;
            Ok::<_, laravel::Error>((m, s))
        })
        .await?;
    assert_eq!(forfeited_seat.status, SeatStatus::Forfeited);
    assert_eq!(forfeited_seat.outcome, Some(SeatOutcome::Forfeited));
    assert_eq!(after_forfeit.current_seat_id, Some(third_seat.id));

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "seat_forfeited"
    });

    app.post(format!("/rooms/{code}/matches/{match_id}/abort"))
        .acting_as(&host)
        .await
        .assert_redirect();

    let aborted = app.scope(async || GameMatch::find_or_fail(match_id).await).await?;
    assert_eq!(aborted.status, MatchStatus::Aborted);
    assert!(aborted.ended_at.is_some());

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["status"] == "aborted"
            && event.payload["reason"] == "aborted"
    });

    app.get(format!("/rooms/{code}"))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn seated_player_leaving_mid_match_and_rejoining_restores_seated_role(app: Application) -> laravel::Result<()> {
    let (host, p2, p3) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            let p3 = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2, p3))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    for player in [&p2, &p3] {
        app.get(format!("/rooms/{code}")).acting_as(player).await.assert_ok();
    }

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    // p2 leaves the room while holding an active Seat.
    app.delete(format!("/rooms/{code}/membership"))
        .acting_as(&p2)
        .await
        .assert_redirect();

    // p2 rejoins and should regain Seated role (not Spectator).
    app.get(format!("/rooms/{code}"))
        .acting_as(&p2)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("myRole", "seated")
        .satisfies("mySeatId", |id: Option<u64>| id.is_some());

    Ok(())
}

#[laravel::test]
async fn kicked_player_reloading_room_during_active_match_is_redirected_home_and_not_readded(
    app: Application,
) -> laravel::Result<()> {
    let (host, p2, p3) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            let p3 = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2, p3))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    let p2_initial = app.get(format!("/rooms/{code}")).acting_as(&p2).await;
    p2_initial.assert_ok();
    let p2_html = p2_initial.text();
    let p2_version = p2_html
        .split("\"version\":\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .or_else(|| {
            p2_html
                .split("&quot;version&quot;:&quot;")
                .nth(1)
                .and_then(|s| s.split("&quot;").next())
        })
        .unwrap_or("")
        .to_string();

    app.get(format!("/rooms/{code}")).acting_as(&p3).await.assert_ok();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .await
        .assert_redirect();

    let (match_id, p2_seat_id) = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            let m = room.active_match().await?.expect("active match");
            let seats = m.seats_in_order().await?;
            let p2_seat = seats.iter().find(|s| s.player_id == p2.id).expect("p2 seat");
            Ok::<_, laravel::Error>((m.id, p2_seat.id))
        })
        .await?;

    let kick_broadcasts = broadcast::fake();

    app.post(format!("/rooms/{code}/seats/{p2_seat_id}/forfeit"))
        .acting_as(&host)
        .json(serde_json::json!({ "kick": true }))
        .await
        .assert_redirect();

    kick_broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "seat_forfeited"
    });
    kick_broadcasts.assert_broadcasted_where::<RoomUpdated>(|event| {
        event.channels == [format!("presence-rooms.{code}")] && event.payload["reason"] == "member_left"
    });

    let p2_member_after_kick = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            room.membership_for(p2.id).await
        })
        .await?;
    assert!(p2_member_after_kick.is_none());

    let broadcasts = broadcast::fake();

    // Reverb-triggered partial Inertia reload must redirect home and not recreate membership.
    app.get(format!("/rooms/{code}"))
        .acting_as(&p2)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &p2_version)
        .header("X-Inertia-Partial-Data", "room")
        .await
        .assert_redirect_to("/");

    // Full page refresh while the match is still active must also redirect home.
    app.get(format!("/rooms/{code}"))
        .acting_as(&p2)
        .await
        .assert_redirect_to("/");

    // Submitting POST /rooms/join while forfeited from the active match must also be blocked.
    let join_res = app
        .post("/rooms/join")
        .acting_as(&p2)
        .json(serde_json::json!({ "code": code }))
        .await;
    join_res.assert_status(422);
    assert!(join_res.json()["errors"]["code"].is_array());

    let p2_member_still_absent = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            room.membership_for(p2.id).await
        })
        .await?;
    assert!(p2_member_still_absent.is_none());

    broadcasts.assert_not_broadcasted::<RoomUpdated>();

    // Once the active match ends, the kicked player may explicitly rejoin via POST /rooms/join.
    app.post(format!("/rooms/{code}/matches/{match_id}/abort"))
        .acting_as(&host)
        .await
        .assert_redirect();

    app.post("/rooms/join")
        .acting_as(&p2)
        .json(serde_json::json!({ "code": code }))
        .await
        .assert_redirect_to(format!("/rooms/{code}"));

    let p2_rejoined = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            room.membership_for(p2.id).await
        })
        .await?;
    assert!(p2_rejoined.is_some());

    Ok(())
}

#[laravel::test]
async fn host_launching_match_with_inline_game_and_settings_persists_and_launches_selected_game(
    app: Application,
) -> laravel::Result<()> {
    let (host, p2) = app
        .scope(async || {
            let host = Player::factory().create().await?;
            let p2 = Player::factory().create().await?;
            Ok::<_, laravel::Error>((host, p2))
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&host)
        .await
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    app.get(format!("/rooms/{code}")).acting_as(&p2).await.assert_ok();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(&host)
        .json(serde_json::json!({
            "selected_game": "pusoy_dos",
            "settings": {
                "pusoy_dos": {
                    "end_mode": "play_to_last",
                    "bombs_enabled": true,
                }
            }
        }))
        .await
        .assert_redirect();

    let (room, active) = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(&code)).first_or_fail().await?;
            let active = room.active_match().await?.expect("active match");
            Ok::<_, laravel::Error>((room, active))
        })
        .await?;

    assert_eq!(room.selected_game, GameKind::PusoyDos);
    assert_eq!(room.settings.pusoy_dos.end_mode, EndMode::PlayToLast);
    assert!(room.settings.pusoy_dos.bombs_enabled);
    assert_eq!(active.game, GameKind::PusoyDos);
    assert_eq!(active.state["public"]["rules"]["end_mode"], "play_to_last");
    assert_eq!(active.state["public"]["rules"]["bombs_enabled"], true);

    Ok(())
}
