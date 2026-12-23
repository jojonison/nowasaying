use app::models::Player;
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_view_the_register_page(app: Application) {
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Register")
        .equals("auth.player", serde_json::Value::Null);
}

#[laravel::test]
async fn players_can_register_with_username_and_password(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("username", "Alice_One"),
            ("password", "secret123"),
            ("password_confirmation", "secret123"),
        ])
        .await;

    let player = Player::query()
        .filter(Player::username.eq("alice_one"))
        .first_or_fail()
        .await?;

    assert!(hash::check("secret123", &player.password).await);

    response.assert_redirect_to("/").assert_authenticated_as(&player);

    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .scope("auth.player", |p| {
            p.equals("id", player.id)
                .equals("username", "alice_one")
                .equals("role", "player")
                .equals("isBanned", false)
                .missing("password")
                .missing("remember_token")
                .missing("email")
        });

    Ok(())
}

#[laravel::test]
async fn duplicate_usernames_are_rejected_case_insensitively(app: Application) -> laravel::Result<()> {
    create!(Player::factory() {
        username: "existing_player",
    })
    .await?;

    app.post("/register")
        .from("/register")
        .form([
            ("username", "EXISTING_PLAYER"),
            ("password", "secret123"),
            ("password_confirmation", "secret123"),
        ])
        .await
        .assert_redirect_to("/register")
        .assert_redirect_back_with_errors(&["username"])
        .assert_guest();

    app.assert_database_count("players", 1).await;

    Ok(())
}

#[laravel::test]
async fn guests_can_view_the_login_page(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .equals("auth.player", serde_json::Value::Null);
}

#[laravel::test]
async fn players_can_log_in_case_insensitively(app: Application) -> laravel::Result<()> {
    let player = create!(Player::factory() {
        username: "bob_dealer",
        password: "password123",
    })
    .await?;

    let response = app
        .post("/login")
        .form([("username", "Bob_Dealer"), ("password", "password123")])
        .await;

    response.assert_redirect_to("/").assert_authenticated_as(&player);

    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .scope("auth.player", |p| {
            p.equals("id", player.id)
                .equals("username", "bob_dealer")
                .equals("role", "player")
                .equals("isBanned", false)
        });

    Ok(())
}

#[laravel::test]
async fn login_rejects_invalid_credentials_with_error_on_username(app: Application) -> laravel::Result<()> {
    create!(Player::factory() {
        username: "carol",
        password: "correct-password",
    })
    .await?;

    app.post("/login")
        .from("/login")
        .form([("username", "carol"), ("password", "wrong-password")])
        .await
        .assert_redirect_to("/login")
        .assert_redirect_back_with_errors(&["username"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn signed_in_players_can_log_out(app: Application) -> laravel::Result<()> {
    let player = Player::factory().create().await?;

    let response = app.post("/logout").acting_as(&player).await;

    response.assert_redirect_to("/").assert_guest();

    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("auth.player", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn guests_hitting_protected_routes_redirect_to_login(app: Application) {
    app.post("/logout").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn signed_in_players_are_redirected_away_from_guest_pages(app: Application) -> laravel::Result<()> {
    let player = Player::factory().create().await?;

    app.get("/login").acting_as(&player).await.assert_redirect_to("/");

    app.get("/register").acting_as(&player).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn banned_players_cannot_log_in_and_see_ban_reason(app: Application) -> laravel::Result<()> {
    create!(Player::factory().banned_with_reason("Cheating in Wordy") {
        username: "banned_user",
        password: "password123",
    })
    .await?;

    app.post("/login")
        .from("/login")
        .form([("username", "banned_user"), ("password", "password123")])
        .await
        .assert_redirect_to("/login")
        .assert_redirect_back_with_errors(&["username"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn signed_in_player_banned_mid_session_is_logged_out_on_next_request(app: Application) -> laravel::Result<()> {
    let player = create!(Player::factory() {
        username: "mid_session",
        password: "password123",
    })
    .await?;

    let login_res = app
        .post("/login")
        .form([("username", "mid_session"), ("password", "password123")])
        .await;
    login_res.assert_redirect_to("/").assert_authenticated_as(&player);

    let mut reloaded = Player::find_or_fail(player.id).await?;
    laravel::model::update!(reloaded {
        banned_at: Some(laravel::now()),
        ban_reason: Some("Rule violation".to_owned()),
    })
    .await?;

    app.get("/")
        .with_cookies_from(&login_res)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}
