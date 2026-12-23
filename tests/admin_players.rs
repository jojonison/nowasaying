use app::models::{
    GameKind, GameMatch, MatchStatus, Player, PlayerRole, Room, RoomMembership, RoomMembershipRole, RoomStatus, Seat,
    SeatStatus,
};
use laravel::db::{self, col, values};
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn guests_are_redirected_to_login_for_admin_player_routes(app: Application) -> laravel::Result<()> {
    let target = Player::factory().create().await?;

    app.get("/admin/players").await.assert_redirect_to("/login");
    app.get("/admin/players/create").await.assert_redirect_to("/login");
    app.post("/admin/players")
        .form([("username", "newbie"), ("password", "password123"), ("role", "player")])
        .await
        .assert_redirect_to("/login");
    app.get(format!("/admin/players/{}/edit", target.id))
        .await
        .assert_redirect_to("/login");
    app.patch(format!("/admin/players/{}", target.id))
        .form([("username", "updated"), ("role", "player")])
        .await
        .assert_redirect_to("/login");
    app.post(format!("/admin/players/{}/ban", target.id))
        .form([("reason", "spam")])
        .await
        .assert_redirect_to("/login");
    app.delete(format!("/admin/players/{}/ban", target.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn non_admin_players_receive_403_on_admin_player_routes(app: Application) -> laravel::Result<()> {
    let player = Player::factory().create().await?;
    let target = Player::factory().create().await?;

    app.get("/admin/players").acting_as(&player).await.assert_forbidden();
    app.get("/admin/players/create")
        .acting_as(&player)
        .await
        .assert_forbidden();
    app.post("/admin/players")
        .acting_as(&player)
        .form([("username", "newbie"), ("password", "password123"), ("role", "player")])
        .await
        .assert_forbidden();
    app.get(format!("/admin/players/{}/edit", target.id))
        .acting_as(&player)
        .await
        .assert_forbidden();
    app.patch(format!("/admin/players/{}", target.id))
        .acting_as(&player)
        .form([("username", "updated"), ("role", "player")])
        .await
        .assert_forbidden();
    app.post(format!("/admin/players/{}/ban", target.id))
        .acting_as(&player)
        .form([("reason", "spam")])
        .await
        .assert_forbidden();
    app.delete(format!("/admin/players/{}/ban", target.id))
        .acting_as(&player)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admin_can_list_search_and_filter_players(app: Application) -> laravel::Result<()> {
    let admin = create!(Player::factory().admin() { username: "boss_admin" }).await?;
    let active_alice = create!(Player::factory() { username: "alice_gamer" }).await?;
    let banned_bob = create!(Player::factory().banned_with_reason("AFK") { username: "bob_banned" }).await?;

    app.get("/admin/players")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Players/Index")
        .equals("summary.totalCount", 3)
        .equals("summary.adminCount", 1)
        .equals("summary.bannedCount", 1);

    app.get("/admin/players?search=ALICE")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("players.total", 1)
        .equals("players.data.0.id", active_alice.id);

    app.get("/admin/players?role=admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("players.total", 1)
        .equals("players.data.0.id", admin.id);

    app.get("/admin/players?status=banned")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("players.total", 1)
        .equals("players.data.0.id", banned_bob.id)
        .equals("players.data.0.banReason", "AFK");

    Ok(())
}

#[laravel::test]
async fn admin_can_create_players_and_duplicate_usernames_fail(app: Application) -> laravel::Result<()> {
    let admin = Player::factory().admin().create().await?;

    app.post("/admin/players")
        .acting_as(&admin)
        .form([("username", "New_Admin"), ("password", "secret123"), ("role", "admin")])
        .await
        .assert_redirect_to("/admin/players");

    let created = Player::query()
        .filter(Player::username.eq("new_admin"))
        .first_or_fail()
        .await?;
    assert_eq!(created.role, PlayerRole::Admin);
    assert!(hash::check("secret123", &created.password).await);

    app.post("/admin/players")
        .from("/admin/players/create")
        .acting_as(&admin)
        .form([("username", "NEW_ADMIN"), ("password", "secret123"), ("role", "player")])
        .await
        .assert_redirect_to("/admin/players/create")
        .assert_redirect_back_with_errors(&["username"]);

    Ok(())
}

#[laravel::test]
async fn admin_can_update_player_and_resetting_password_invalidates_sessions(app: Application) -> laravel::Result<()> {
    let admin = Player::factory().admin().create().await?;
    let target = create!(Player::factory() {
        username: "charlie",
        password: "oldpassword1",
    })
    .await?;

    // Keep current username and blank password -> preserves password
    app.patch(format!("/admin/players/{}", target.id))
        .acting_as(&admin)
        .form([("username", "charlie"), ("role", "admin"), ("password", "")])
        .await
        .assert_redirect_to("/admin/players");

    let updated = Player::find_or_fail(target.id).await?;
    assert_eq!(updated.role, PlayerRole::Admin);
    assert!(hash::check("oldpassword1", &updated.password).await);

    // Seed a database session row and remember_token for target
    db::table("players")
        .filter(col("id").eq(target.id as i64))
        .update(values! { remember_token: "tok123" })
        .await?;
    db::table("sessions")
        .insert(values! {
            id: "sess_charlie_1",
            user_id: target.id as i64,
            payload: "{}",
            last_activity: laravel::now(),
        })
        .await?;

    app.patch(format!("/admin/players/{}", target.id))
        .acting_as(&admin)
        .form([
            ("username", "charlie_renamed"),
            ("role", "player"),
            ("password", "newpassword99"),
        ])
        .await
        .assert_redirect_to("/admin/players");

    let reloaded = Player::find_or_fail(target.id).await?;
    assert_eq!(reloaded.username, "charlie_renamed");
    assert_eq!(reloaded.role, PlayerRole::Player);
    assert!(reloaded.remember_token.is_none());
    assert!(hash::check("newpassword99", &reloaded.password).await);

    let session_count = db::table("sessions")
        .filter(col("user_id").eq(target.id as i64))
        .count()
        .await?;
    assert_eq!(session_count, 0);

    Ok(())
}

#[laravel::test]
async fn admin_guardrails_block_self_ban_self_demote_and_last_admin_lockout(app: Application) -> laravel::Result<()> {
    let only_admin = Player::factory().admin().create().await?;

    // Cannot ban self
    app.post(format!("/admin/players/{}/ban", only_admin.id))
        .acting_as(&only_admin)
        .form([("reason", "oops")])
        .await
        .assert_forbidden();

    // Cannot demote self
    app.patch(format!("/admin/players/{}", only_admin.id))
        .from(&format!("/admin/players/{}/edit", only_admin.id))
        .acting_as(&only_admin)
        .form([("username", only_admin.username.as_str()), ("role", "player")])
        .await
        .assert_redirect_back_with_errors(&["role"]);

    // Add a second admin -> now first admin can demote or ban the second admin
    let second_admin = Player::factory().admin().create().await?;
    app.post(format!("/admin/players/{}/ban", second_admin.id))
        .acting_as(&only_admin)
        .form([("reason", "inactive")])
        .await
        .assert_redirect_to("/admin/players");

    let reloaded_second = Player::find_or_fail(second_admin.id).await?;
    assert!(reloaded_second.is_banned());

    Ok(())
}

#[laravel::test]
async fn banning_clears_sessions_removes_from_open_rooms_and_unbanning_restores_access(
    app: Application,
) -> laravel::Result<()> {
    let admin = Player::factory().admin().create().await?;
    let host_target = create!(Player::factory() { username: "troublemaker" }).await?;
    let peer = create!(Player::factory() { username: "peer_player" }).await?;

    let room = Room::factory().for_(Room::host, &host_target).create().await?;
    create!(RoomMembership {
        room_id: room.id,
        player_id: host_target.id,
        role: RoomMembershipRole::Seated,
        joined_at: laravel::now().timestamp(),
    })
    .await?;
    create!(RoomMembership {
        room_id: room.id,
        player_id: peer.id,
        role: RoomMembershipRole::Seated,
        joined_at: laravel::now().timestamp() + 1.seconds(),
    })
    .await?;

    let game_match = create!(GameMatch {
        room_id: room.id,
        game: GameKind::Wordy,
        status: MatchStatus::Active,
        started_at: laravel::now(),
        state: serde_json::json!({}),
    })
    .await?;
    let seat = create!(Seat {
        match_id: game_match.id,
        player_id: host_target.id,
        seat_order: 0,
        status: SeatStatus::Active,
    })
    .await?;

    db::table("sessions")
        .insert(values! {
            id: "sess_troublemaker",
            user_id: host_target.id as i64,
            payload: "{}",
            last_activity: laravel::now(),
        })
        .await?;

    app.post(format!("/admin/players/{}/ban", host_target.id))
        .acting_as(&admin)
        .form([("reason", "Disrupting rooms")])
        .await
        .assert_redirect_to("/admin/players");

    let banned = Player::find_or_fail(host_target.id).await?;
    assert!(banned.is_banned());
    assert_eq!(banned.ban_reason.as_deref(), Some("Disrupting rooms"));

    // Sessions deleted
    let session_count = db::table("sessions")
        .filter(col("user_id").eq(host_target.id as i64))
        .count()
        .await?;
    assert_eq!(session_count, 0);

    // Removed from open room & host transferred to peer
    let updated_room = Room::find_or_fail(room.id).await?;
    assert_eq!(updated_room.status, RoomStatus::Open);
    assert_eq!(updated_room.host_id, peer.id);
    assert!(!updated_room.is_member(host_target.id).await?);

    // Active match seat remains intact for Host to handle
    let reloaded_seat = Seat::find_or_fail(seat.id).await?;
    assert_eq!(reloaded_seat.status, SeatStatus::Active);

    // Profile remains viewable with isBanned = true
    app.get(format!("/players/{}", host_target.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Players/Show")
        .equals("profile.isBanned", true);

    // Unban restores login
    app.delete(format!("/admin/players/{}/ban", host_target.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/players");

    let unbanned = Player::find_or_fail(host_target.id).await?;
    assert!(!unbanned.is_banned());
    assert!(unbanned.ban_reason.is_none());

    app.post("/login")
        .form([("username", "troublemaker"), ("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&unbanned);

    Ok(())
}

#[laravel::test]
async fn database_seeder_is_idempotent_and_creates_three_users(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;
    app.seed(app::seeders::database).await;

    app.assert_database_count("players", 3).await;

    let admin = Player::query()
        .filter(Player::username.eq("admin"))
        .first_or_fail()
        .await?;
    let user1 = Player::query()
        .filter(Player::username.eq("testuser1"))
        .first_or_fail()
        .await?;
    let user2 = Player::query()
        .filter(Player::username.eq("testuser2"))
        .first_or_fail()
        .await?;

    assert_eq!(admin.role, PlayerRole::Admin);
    assert_eq!(user1.role, PlayerRole::Player);
    assert_eq!(user2.role, PlayerRole::Player);

    assert!(hash::check("password", &admin.password).await);
    assert!(hash::check("password", &user1.password).await);
    assert!(hash::check("password", &user2.password).await);

    Ok(())
}
