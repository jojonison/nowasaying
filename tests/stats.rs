use app::models::{GameKind, GameMatch, MatchStatus, Player, PusoyDosHand, Room, RoomSettings, Seat, WordySubmission};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

async fn create_room_for(host: &Player) -> laravel::Result<Room> {
    let code = Room::generate_unique_code().await?;
    laravel::model::create!(Room {
        code: &code,
        host_id: host.id,
        selected_game: GameKind::Wordy,
        settings: RoomSettings::default(),
    })
    .await
}

async fn create_match_with_seats(
    room: &Room,
    game: GameKind,
    status: MatchStatus,
    winner: Option<&Player>,
    ended_at: Option<Timestamp>,
    players: &[&Player],
) -> laravel::Result<GameMatch> {
    let game_match = laravel::model::create!(GameMatch {
        room_id: room.id,
        game,
        status,
        state: json!({}),
        winner_player_id: winner.map(|p| p.id),
        ended_at,
    })
    .await?;

    for (idx, player) in players.iter().enumerate() {
        let placement = match (status, winner) {
            (MatchStatus::Completed, Some(w)) if w.id == player.id => Some(1),
            (MatchStatus::Completed, Some(_)) => Some(idx as i32 + 2),
            _ => None,
        };
        let outcome = match (status, winner) {
            (MatchStatus::Completed, Some(w)) if w.id == player.id => Some("winner".to_string()),
            (MatchStatus::Completed, Some(_)) => Some("lost".to_string()),
            _ => None,
        };

        laravel::model::create!(Seat {
            match_id: game_match.id,
            player_id: player.id,
            seat_order: idx as i32 + 1,
            placement,
            outcome,
        })
        .await?;
    }

    Ok(game_match)
}

#[laravel::test]
async fn stats_and_player_profiles_require_authentication(app: Application) -> laravel::Result<()> {
    let player = app.scope(async || Player::factory().create().await).await?;

    app.get("/stats").await.assert_redirect_to("/login");
    app.get(format!("/players/{}", player.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn overall_leaderboard_excludes_active_and_aborted_and_ranks_correctly(app: Application) -> laravel::Result<()> {
    let (viewer, alice, bob, carol, room_code, completed_ids) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let carol = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;
            let now = laravel::now().timestamp();

            // Alice: 2 wins / 2 played (100%). Bob: 1 win / 3 played (33.3%). Carol: 0 wins / 1 played (0%).
            let m1 = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&alice),
                Some(now),
                &[&alice, &bob],
            )
            .await?;
            let m2 = create_match_with_seats(
                &room,
                GameKind::PusoyDos,
                MatchStatus::Completed,
                Some(&alice),
                Some(now),
                &[&alice, &bob],
            )
            .await?;
            let m3 = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&bob),
                Some(now),
                &[&bob, &carol],
            )
            .await?;

            // Excluded: active and aborted Matches must not count toward any stat or log.
            let _active =
                create_match_with_seats(&room, GameKind::Wordy, MatchStatus::Active, None, None, &[&carol, &bob])
                    .await?;
            let _aborted = create_match_with_seats(
                &room,
                GameKind::PusoyDos,
                MatchStatus::Aborted,
                Some(&carol),
                Some(now),
                &[&carol, &alice],
            )
            .await?;

            Ok::<_, laravel::Error>((alice.clone(), alice, bob, carol, room.code, vec![m1.id, m2.id, m3.id]))
        })
        .await?;

    let _ = completed_ids;

    app.get("/stats?period=bogus&tab=unknown")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("period", "all")
        .equals("tab", "overall")
        .equals("overall.summary.totalMatches", 3)
        .equals("overall.summary.activePlayers", 3)
        .equals("overall.summary.wordyMatches", 2)
        .equals("overall.summary.pusoyDosMatches", 1)
        .equals("overall.summary.tongitsMatches", 0)
        .has_count("overall.leaderboard", 3)
        .first("overall.leaderboard", |row| {
            row.equals("rank", 1)
                .equals("playerId", alice.id)
                .equals("username", alice.username.as_str())
                .equals("wins", 2)
                .equals("matchesPlayed", 2)
                .equals("winRate", 100.0)
        })
        .scope("overall.leaderboard.1", |row| {
            row.equals("rank", 2)
                .equals("playerId", bob.id)
                .equals("wins", 1)
                .equals("matchesPlayed", 3)
                .equals("winRate", 33.3)
                .etc()
        })
        .scope("overall.leaderboard.2", |row| {
            row.equals("rank", 3)
                .equals("playerId", carol.id)
                .equals("wins", 0)
                .equals("matchesPlayed", 1)
                .equals("winRate", 0.0)
                .etc()
        })
        .has_count("overall.recentMatches", 3)
        .each("overall.recentMatches", |m| {
            m.equals("roomCode", room_code.as_str()).etc()
        });

    Ok(())
}

#[laravel::test]
async fn today_filter_scopes_strictly_to_utc_today_using_time_travel(app: Application) -> laravel::Result<()> {
    let base: Timestamp = "2026-12-22T15:00:00Z".parse().expect("valid timestamp");
    app.travel_to(base);

    let (alice, bob, yesterday_match_id, today_match_id) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;

            let yesterday_end = laravel::now().minus(1.day()).timestamp();
            let yesterday_match = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&bob),
                Some(yesterday_end),
                &[&alice, &bob],
            )
            .await?;

            let today_end = laravel::now().timestamp();
            let today_match = create_match_with_seats(
                &room,
                GameKind::PusoyDos,
                MatchStatus::Completed,
                Some(&alice),
                Some(today_end),
                &[&alice, &bob],
            )
            .await?;

            // Keep WordySubmission unused warning away until Slice 2.
            let _ = std::marker::PhantomData::<WordySubmission>;

            Ok::<_, laravel::Error>((alice, bob, yesterday_match.id, today_match.id))
        })
        .await?;

    // All-Time sees both Matches.
    app.get("/stats?period=all&tab=overall")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("overall.summary.totalMatches", 2)
        .has_count("overall.recentMatches", 2);

    // Today sees only today's Match (Alice won).
    app.get("/stats?period=today&tab=overall")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("period", "today")
        .equals("overall.summary.totalMatches", 1)
        .has_count("overall.recentMatches", 1)
        .first("overall.recentMatches", |m| m.equals("id", today_match_id).etc())
        .first("overall.leaderboard", |row| {
            row.equals("playerId", alice.id).equals("wins", 1).etc()
        })
        .scope("overall.leaderboard.1", |row| {
            row.equals("playerId", bob.id).equals("wins", 0).etc()
        });

    let _ = yesterday_match_id;

    // Advancing past UTC midnight moves today's Match out of Today.
    app.travel(10.hours());
    app.get("/stats?period=today&tab=overall")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("overall.summary.totalMatches", 0)
        .has_count("overall.leaderboard", 0)
        .has_count("overall.recentMatches", 0);

    Ok(())
}

async fn create_wordy_submission(
    game_match: &GameMatch,
    player: &Player,
    round_number: i32,
    word: &str,
    is_valid: bool,
    is_winner: bool,
) -> laravel::Result<WordySubmission> {
    laravel::model::create!(WordySubmission {
        match_id: game_match.id,
        player_id: player.id,
        round_number,
        word,
        length: word.len() as i32,
        is_valid,
        is_winner,
    })
    .await
}

#[laravel::test]
async fn wordy_stats_deduplicates_top_5_words_and_computes_metrics(app: Application) -> laravel::Result<()> {
    let base: Timestamp = "2026-12-22T15:00:00Z".parse().expect("valid timestamp");
    app.travel_to(base);

    let (alice, bob, carol) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let carol = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;

            // Yesterday's completed Wordy Match (included in All-Time, excluded from Today).
            let yesterday_end = laravel::now().minus(1.day()).timestamp();
            let m_yesterday = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&alice),
                Some(yesterday_end),
                &[&alice, &bob],
            )
            .await?;
            create_wordy_submission(&m_yesterday, &alice, 1, "encyclopedia", true, true).await?; // 12

            // Today's completed Wordy Match.
            let today_end = laravel::now().timestamp();
            let m_today = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&alice),
                Some(today_end),
                &[&alice, &bob, &carol],
            )
            .await?;
            // Same player submits same word with different casing twice -> must deduplicate to 1 entry!
            create_wordy_submission(&m_today, &alice, 1, "PLANET", true, true).await?; // 6
            create_wordy_submission(&m_today, &alice, 2, "planet", true, false).await?; // dup of alice's planet
            // Different player submits "planet" -> MUST appear separately.
            create_wordy_submission(&m_today, &bob, 1, "planet", true, false).await?; // 6
            // Invalid super-long word -> MUST be excluded from Top 5 and avg length, counted in total submissions.
            create_wordy_submission(&m_today, &bob, 2, "supercalifragilistic", false, false).await?;
            // More distinct valid words to test Top 5 cap.
            create_wordy_submission(&m_today, &bob, 3, "triangle", true, true).await?; // 8
            create_wordy_submission(&m_today, &carol, 1, "oranges", true, false).await?; // 7
            create_wordy_submission(&m_today, &carol, 2, "apple", true, false).await?; // 5
            create_wordy_submission(&m_today, &carol, 3, "cat", true, false).await?; // 3

            // Active and aborted Wordy Matches -> completely excluded.
            let m_active = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Active,
                None,
                None,
                &[&alice, &carol],
            )
            .await?;
            create_wordy_submission(&m_active, &carol, 1, "abcdefghijklmnop", true, true).await?;

            let m_aborted = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Aborted,
                Some(&carol),
                Some(today_end),
                &[&alice, &carol],
            )
            .await?;
            create_wordy_submission(&m_aborted, &carol, 1, "zyxwvutsrqponml", true, true).await?;

            Ok::<_, laravel::Error>((alice, bob, carol))
        })
        .await?;

    // All-Time:
    // Alice: 2 match wins / 2 played, 2 round wins, valid subs = [12, 6, 6] => avg 8.0, 3/3 = 100.0%
    // Bob:   0 match wins / 2 played, 1 round win, valid subs = [6, 8] => avg 7.0, 2/3 = 66.7%
    // Carol: 0 match wins / 1 played, 0 round wins, valid subs = [7, 5, 3] => avg 5.0, 3/3 = 100.0%
    // Overall All-Time: 2 completed matches, 9 total subs, 8 valid subs, avg = (12+6+6+6+8+7+5+3)/8 = 53/8 = 6.625 -> 6.6, accuracy = 8/9 = 88.9%
    // Top 5 deduped words (ordered by length desc):
    // 1. encyclopedia (12, alice)
    // 2. triangle (8, bob)
    // 3. oranges (7, carol)
    // 4. planet (6, alice)
    // 5. planet (6, bob)
    // (alice's duplicate "planet" excluded; "apple" (5) & "cat" (3) cut off by LIMIT 5; invalid & active/aborted excluded)
    app.get("/stats?period=all&tab=wordy")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("period", "all")
        .equals("tab", "wordy")
        .equals("wordy.summary.totalMatches", 2)
        .equals("wordy.summary.totalSubmissions", 9)
        .equals("wordy.summary.totalValidSubmissions", 8)
        .equals("wordy.summary.avgValidWordLength", 6.6)
        .equals("wordy.summary.validAccuracyPct", 88.9)
        .has_count("wordy.leaderboard", 3)
        .first("wordy.leaderboard", |row| {
            row.equals("rank", 1)
                .equals("playerId", alice.id)
                .equals("matchWins", 2)
                .equals("matchesPlayed", 2)
                .equals("roundWins", 2)
                .equals("avgValidWordLength", 8.0)
                .equals("validAccuracyPct", 100.0)
                .etc()
        })
        .scope("wordy.leaderboard.1", |row| {
            row.equals("rank", 2)
                .equals("playerId", bob.id)
                .equals("matchWins", 0)
                .equals("roundWins", 1)
                .equals("avgValidWordLength", 7.0)
                .equals("validAccuracyPct", 66.7)
                .etc()
        })
        .scope("wordy.leaderboard.2", |row| {
            row.equals("rank", 3)
                .equals("playerId", carol.id)
                .equals("matchWins", 0)
                .equals("roundWins", 0)
                .equals("avgValidWordLength", 5.0)
                .equals("validAccuracyPct", 100.0)
                .etc()
        })
        .has_count("wordy.topLongestWords", 5)
        .first("wordy.topLongestWords", |w| {
            w.equals("rank", 1)
                .equals("word", "encyclopedia")
                .equals("length", 12)
                .equals("playerId", alice.id)
                .etc()
        })
        .scope("wordy.topLongestWords.1", |w| {
            w.equals("rank", 2)
                .equals("word", "triangle")
                .equals("length", 8)
                .equals("playerId", bob.id)
                .etc()
        })
        .scope("wordy.topLongestWords.2", |w| {
            w.equals("rank", 3)
                .equals("word", "oranges")
                .equals("length", 7)
                .equals("playerId", carol.id)
                .etc()
        })
        .scope("wordy.topLongestWords.3", |w| {
            w.equals("rank", 4)
                .equals("word", "planet")
                .equals("length", 6)
                .equals("playerId", alice.id)
                .etc()
        })
        .scope("wordy.topLongestWords.4", |w| {
            w.equals("rank", 5)
                .equals("word", "planet")
                .equals("length", 6)
                .equals("playerId", bob.id)
                .etc()
        });

    // Today excludes yesterday's "encyclopedia".
    app.get("/stats?period=today&tab=wordy")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("wordy.summary.totalMatches", 1)
        .has_count("wordy.topLongestWords", 5)
        .first("wordy.topLongestWords", |w| {
            w.equals("word", "triangle").equals("length", 8).etc()
        })
        .scope("wordy.topLongestWords.4", |w| {
            w.equals("word", "apple").equals("length", 5).etc()
        });

    Ok(())
}

#[laravel::test]
async fn placeholder_game_tabs_render_cleanly(app: Application) -> laravel::Result<()> {
    let viewer = app.scope(async || Player::factory().create().await).await?;

    app.get("/stats?tab=pusoy_dos")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("tab", "pusoy_dos")
        .equals("pusoyDos.summary.totalMatches", 0)
        .equals("pusoyDos.summary.totalFiveCardHands", 0)
        .equals("pusoyDos.summary.avgCardsRemainingOnLoss", 0.0)
        .has_count("pusoyDos.leaderboard", 0)
        .has_count("pusoyDos.topBestHands", 0)
        .equals("overall", serde_json::Value::Null)
        .equals("wordy", serde_json::Value::Null);

    app.get("/stats?tab=tongits")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("tab", "tongits")
        .equals("tongits", serde_json::Value::Null)
        .equals("overall", serde_json::Value::Null)
        .equals("wordy", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn player_profile_shows_record_game_breakdown_highlights_and_recent_matches(
    app: Application,
) -> laravel::Result<()> {
    let base: Timestamp = "2026-12-22T15:00:00Z".parse().expect("valid timestamp");
    app.travel_to(base);

    let (alice, bob, m_pd_id) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;

            // Yesterday: Wordy win for Alice with "encyclopedia" (12).
            let yesterday_end = laravel::now().minus(1.day()).timestamp();
            let m_w_old = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Completed,
                Some(&alice),
                Some(yesterday_end),
                &[&alice, &bob],
            )
            .await?;
            create_wordy_submission(&m_w_old, &alice, 1, "encyclopedia", true, true).await?;
            create_wordy_submission(&m_w_old, &alice, 2, "notawordxyz", false, false).await?;

            // Today: Pusoy Dos loss for Alice.
            let today_end = laravel::now().timestamp();
            let m_pd = create_match_with_seats(
                &room,
                GameKind::PusoyDos,
                MatchStatus::Completed,
                Some(&bob),
                Some(today_end),
                &[&alice, &bob],
            )
            .await?;

            // Today: Tongits win for Alice.
            let _m_tg = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Completed,
                Some(&alice),
                Some(today_end),
                &[&alice, &bob],
            )
            .await?;

            // Excluded: aborted & active Matches for Alice.
            let m_aborted = create_match_with_seats(
                &room,
                GameKind::Wordy,
                MatchStatus::Aborted,
                Some(&alice),
                Some(today_end),
                &[&alice, &bob],
            )
            .await?;
            create_wordy_submission(&m_aborted, &alice, 1, "abortedsuperlong", true, true).await?;

            let _m_active = create_match_with_seats(
                &room,
                GameKind::PusoyDos,
                MatchStatus::Active,
                None,
                None,
                &[&alice, &bob],
            )
            .await?;

            Ok::<_, laravel::Error>((alice, bob, m_pd.id))
        })
        .await?;

    // Missing player returns 404.
    app.get("/players/99999999").acting_as(&alice).await.assert_not_found();

    // All-Time profile for Alice: 3 completed, 2 wins, 1 loss, 66.7%.
    app.get(format!("/players/{}", alice.id))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Players/Show")
        .equals("period", "all")
        .equals("profile.id", alice.id)
        .equals("profile.username", alice.username.as_str())
        .equals("overall.matchesPlayed", 3)
        .equals("overall.wins", 2)
        .equals("overall.losses", 1)
        .equals("overall.winRate", 66.7)
        .has_count("gameBreakdown", 3)
        .first("gameBreakdown", |g| {
            g.equals("game", "wordy")
                .equals("matchesPlayed", 1)
                .equals("wins", 1)
                .equals("winRate", 100.0)
                .etc()
        })
        .scope("gameBreakdown.1", |g| {
            g.equals("game", "pusoy_dos")
                .equals("matchesPlayed", 1)
                .equals("wins", 0)
                .equals("winRate", 0.0)
                .etc()
        })
        .scope("gameBreakdown.2", |g| {
            g.equals("game", "tongits")
                .equals("matchesPlayed", 1)
                .equals("wins", 1)
                .equals("winRate", 100.0)
                .etc()
        })
        .equals("wordyHighlights.matchesPlayed", 1)
        .equals("wordyHighlights.matchWins", 1)
        .equals("wordyHighlights.roundWins", 1)
        .equals("wordyHighlights.longestValidWord", "encyclopedia")
        .equals("wordyHighlights.longestValidWordLength", 12)
        .equals("wordyHighlights.avgValidWordLength", 12.0)
        .equals("wordyHighlights.validSubmissions", 1)
        .equals("wordyHighlights.totalSubmissions", 2)
        .equals("wordyHighlights.validAccuracyPct", 50.0)
        .equals("pusoyDosHighlights.matchesPlayed", 1)
        .equals("pusoyDosHighlights.wins", 0)
        .equals("pusoyDosHighlights.winRate", 0.0)
        .equals("pusoyDosHighlights.avgCardsRemainingOnLoss", 0.0)
        .equals("pusoyDosHighlights.bestHand", serde_json::Value::Null)
        .equals("tongitsHighlights", serde_json::Value::Null)
        .has_count("recentMatches", 3);

    // Today profile for Alice: only 2 completed (Pusoy Dos loss, Tongits win), no Wordy.
    app.get(format!("/players/{}?period=today", alice.id))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("period", "today")
        .equals("overall.matchesPlayed", 2)
        .equals("overall.wins", 1)
        .equals("overall.losses", 1)
        .equals("overall.winRate", 50.0)
        .equals("wordyHighlights.matchesPlayed", 0)
        .equals("wordyHighlights.longestValidWord", serde_json::Value::Null)
        .has_count("recentMatches", 2);

    let _ = m_pd_id;

    Ok(())
}

fn hand_json(codes: &[&str]) -> serde_json::Value {
    serde_json::Value::Array(
        codes
            .iter()
            .map(|c| {
                let card = app::games::cards::Card::parse_code(c).expect("valid card");
                json!({ "rank": card.rank, "suit": card.suit })
            })
            .collect(),
    )
}

#[laravel::test]
async fn pusoy_dos_stats_and_player_highlights_rank_hands_and_filter_period(app: Application) -> laravel::Result<()> {
    let base: Timestamp = "2026-12-22T15:00:00Z".parse().expect("valid timestamp");
    app.travel_to(base);

    let (alice, bob, carol) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let carol = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;

            let yesterday = laravel::now().minus(1.day()).timestamp();
            let today = laravel::now().timestamp();

            // Yesterday completed match: Bob wins, Alice loses with 6 cards left, Carol loses with 10 cards left.
            let m_yesterday = laravel::model::create!(GameMatch {
                room_id: room.id,
                game: GameKind::PusoyDos,
                status: MatchStatus::Completed,
                state: json!({
                    "public": {
                        "standings": [
                            { "seat_id": 1, "player_id": bob.id, "placement": 1, "outcome": "win", "cards_remaining": 0 },
                            { "seat_id": 2, "player_id": alice.id, "placement": 2, "outcome": "loss", "cards_remaining": 6 },
                            { "seat_id": 3, "player_id": carol.id, "placement": 3, "outcome": "loss", "cards_remaining": 10 }
                        ]
                    }
                }),
                winner_player_id: Some(bob.id),
                ended_at: Some(yesterday),
            })
            .await?;
            for (idx, (p, pl, out)) in [(&bob, 1, "win"), (&alice, 2, "loss"), (&carol, 3, "loss")]
                .into_iter()
                .enumerate()
            {
                laravel::model::create!(Seat {
                    match_id: m_yesterday.id,
                    player_id: p.id,
                    seat_order: idx as i32,
                    placement: Some(pl),
                    outcome: Some(out.to_string()),
                })
                .await?;
            }

            // Today completed match: Alice wins, Bob loses with 4 cards left.
            let m_today = laravel::model::create!(GameMatch {
                room_id: room.id,
                game: GameKind::PusoyDos,
                status: MatchStatus::Completed,
                state: json!({
                    "public": {
                        "standings": [
                            { "seat_id": 4, "player_id": alice.id, "placement": 1, "outcome": "win", "cards_remaining": 0 },
                            { "seat_id": 5, "player_id": bob.id, "placement": 2, "outcome": "loss", "cards_remaining": 4 }
                        ]
                    }
                }),
                winner_player_id: Some(alice.id),
                ended_at: Some(today),
            })
            .await?;
            for (idx, (p, pl, out)) in [(&alice, 1, "win"), (&bob, 2, "loss")].into_iter().enumerate() {
                laravel::model::create!(Seat {
                    match_id: m_today.id,
                    player_id: p.id,
                    seat_order: idx as i32,
                    placement: Some(pl),
                    outcome: Some(out.to_string()),
                })
                .await?;
            }

            // Aborted match with a huge Royal Flush — must be EXCLUDED from stats & top hands!
            let m_aborted = laravel::model::create!(GameMatch {
                room_id: room.id,
                game: GameKind::PusoyDos,
                status: MatchStatus::Aborted,
                state: json!({}),
                winner_player_id: None::<u64>,
                ended_at: Some(today),
            })
            .await?;
            laravel::model::create!(PusoyDosHand {
                match_id: m_aborted.id,
                player_id: carol.id,
                category: "royal_flush",
                rank_score: 699_999_999,
                cards: hand_json(&["10D", "JD", "QD", "KD", "AD"]),
            })
            .await?;

            // 6 valid hands across completed matches -> Top 5 must drop the lowest Straight!
            let hands_data = [
                (
                    m_yesterday.id,
                    bob.id,
                    "royal_flush",
                    600_000_003i64,
                    &["10D", "JD", "QD", "KD", "AD"][..],
                    yesterday,
                ),
                (
                    m_today.id,
                    alice.id,
                    "straight_flush",
                    500_000_100i64,
                    &["5S", "6S", "7S", "8S", "9S"][..],
                    today,
                ),
                (
                    m_today.id,
                    alice.id,
                    "four_of_a_kind",
                    400_000_010i64,
                    &["AC", "AS", "AH", "AD", "3C"][..],
                    today,
                ),
                (
                    m_yesterday.id,
                    carol.id,
                    "full_house",
                    300_000_009i64,
                    &["KC", "KS", "KH", "4C", "4S"][..],
                    yesterday,
                ),
                (
                    m_today.id,
                    bob.id,
                    "flush",
                    200_050_000i64,
                    &["3H", "6H", "8H", "JH", "KH"][..],
                    today,
                ),
                (
                    m_yesterday.id,
                    alice.id,
                    "straight",
                    100_000_010i64,
                    &["3C", "4S", "5H", "6D", "7C"][..],
                    yesterday,
                ),
            ];
            for (match_id, player_id, category, rank_score, cards, ts) in hands_data {
                laravel::model::create!(PusoyDosHand {
                    match_id,
                    player_id,
                    category,
                    rank_score,
                    cards: hand_json(cards),
                    created_at: ts,
                })
                .await?;
            }

            Ok::<_, laravel::Error>((alice, bob, carol))
        })
        .await?;

    // All-Time Pusoy Dos tab: 2 matches, 6 hands, avg cards on loss = (6 + 10 + 4) / 3 = 6.7.
    app.get("/stats?period=all&tab=pusoy_dos")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("period", "all")
        .equals("tab", "pusoy_dos")
        .equals("pusoyDos.summary.totalMatches", 2)
        .equals("pusoyDos.summary.totalFiveCardHands", 6)
        .equals("pusoyDos.summary.avgCardsRemainingOnLoss", 6.7)
        .has_count("pusoyDos.leaderboard", 3)
        // Alice & Bob tied at 1 win / 2 played (50%); Bob has lower avg cards on loss (4.0 < 6.0)!
        .first("pusoyDos.leaderboard", |row| {
            row.equals("rank", 1)
                .equals("playerId", bob.id)
                .equals("wins", 1)
                .equals("matchesPlayed", 2)
                .equals("winRate", 50.0)
                .equals("avgCardsRemainingOnLoss", 4.0)
                .etc()
        })
        .scope("pusoyDos.leaderboard.1", |row| {
            row.equals("rank", 2)
                .equals("playerId", alice.id)
                .equals("wins", 1)
                .equals("matchesPlayed", 2)
                .equals("winRate", 50.0)
                .equals("avgCardsRemainingOnLoss", 6.0)
                .etc()
        })
        .scope("pusoyDos.leaderboard.2", |row| {
            row.equals("rank", 3)
                .equals("playerId", carol.id)
                .equals("wins", 0)
                .equals("matchesPlayed", 1)
                .equals("avgCardsRemainingOnLoss", 10.0)
                .etc()
        })
        .has_count("pusoyDos.topBestHands", 5)
        .first("pusoyDos.topBestHands", |hand| {
            hand.equals("rank", 1)
                .equals("category", "royal_flush")
                .equals("categoryLabel", "Royal Flush")
                .equals("rankScore", 600_000_003)
                .equals("playerId", bob.id)
                .has_count("cards", 5)
                .etc()
        })
        .scope("pusoyDos.topBestHands.4", |hand| {
            hand.equals("rank", 5)
                .equals("category", "flush")
                .equals("playerId", bob.id)
                .has_count("cards", 5)
                .etc()
        });

    // Today Pusoy Dos tab: only m_today (1 match, 3 hands, Alice wins, Bob loses with 4 cards).
    app.get("/stats?period=today&tab=pusoy_dos")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("period", "today")
        .equals("pusoyDos.summary.totalMatches", 1)
        .equals("pusoyDos.summary.totalFiveCardHands", 3)
        .equals("pusoyDos.summary.avgCardsRemainingOnLoss", 4.0)
        .has_count("pusoyDos.topBestHands", 3)
        .first("pusoyDos.topBestHands", |hand| {
            hand.equals("category", "straight_flush")
                .equals("playerId", alice.id)
                .has_count("cards", 5)
                .etc()
        });

    // Overall tab includes the 2 completed Pusoy Dos matches automatically.
    app.get("/stats?period=all&tab=overall")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("overall.summary.totalMatches", 2)
        .equals("overall.summary.pusoyDosMatches", 2)
        .has_count("overall.recentMatches", 2);

    // Player profile exposes Pusoy Dos personal highlights including best 5-card hand!
    app.get(format!("/players/{}", alice.id))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pusoyDosHighlights.matchesPlayed", 2)
        .equals("pusoyDosHighlights.wins", 1)
        .equals("pusoyDosHighlights.winRate", 50.0)
        .equals("pusoyDosHighlights.avgCardsRemainingOnLoss", 6.0)
        .equals("pusoyDosHighlights.bestHand.category", "straight_flush")
        .equals("pusoyDosHighlights.bestHand.categoryLabel", "Straight Flush")
        .has_count("pusoyDosHighlights.bestHand.cards", 5);

    // Advancing past UTC midnight clears Today Pusoy Dos stats.
    app.travel(10.hours());
    app.get("/stats?period=today&tab=pusoy_dos")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pusoyDos.summary.totalMatches", 0)
        .equals("pusoyDos.summary.totalFiveCardHands", 0)
        .has_count("pusoyDos.topBestHands", 0);

    Ok(())
}
