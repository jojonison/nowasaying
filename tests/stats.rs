use app::models::{
    GameKind, GameMatch, MatchStatus, Player, PusoyDosHand, Room, RoomSettings, Seat, TongitsHandResult, TongitsMeld,
    WordySubmission,
};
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
async fn empty_game_tabs_render_cleanly(app: Application) -> laravel::Result<()> {
    let spectator = app.scope(async || Player::factory().create().await).await?;

    app.get("/stats?tab=pusoy_dos")
        .acting_as(&spectator)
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
        .acting_as(&spectator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("tab", "tongits")
        .equals("tongits.summary.totalMatches", 0)
        .equals("tongits.summary.totalTongitsWins", 0)
        .equals("tongits.summary.totalFightWins", 0)
        .equals("tongits.summary.totalBurns", 0)
        .equals("tongits.summary.fastestTongitsTurns", serde_json::Value::Null)
        .has_count("tongits.leaderboard", 0)
        .has_count("tongits.fastestTongits", 0)
        .has_count("tongits.bestSets", 0)
        .has_count("tongits.longestRuns", 0)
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
        .equals("tongitsHighlights.matchesPlayed", 1)
        .equals("tongitsHighlights.wins", 1)
        .equals("tongitsHighlights.winRate", 100.0)
        .equals("tongitsHighlights.tongitsWins", 0)
        .equals("tongitsHighlights.fightWins", 0)
        .equals("tongitsHighlights.timesBurned", 0)
        .equals("tongitsHighlights.longestWinStreak", 1)
        .equals("tongitsHighlights.fastestTongitsTurns", serde_json::Value::Null)
        .equals("tongitsHighlights.bestMeld", serde_json::Value::Null)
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

struct HandResultSeed<'a> {
    hand_number: i32,
    is_winner: bool,
    win_method: Option<&'a str>,
    is_burned: bool,
    deadwood: i32,
    turn_count: i32,
    created_at: Timestamp,
}

async fn create_tongits_hand_result(
    game_match: &GameMatch,
    player: &Player,
    seed: HandResultSeed<'_>,
) -> laravel::Result<TongitsHandResult> {
    laravel::model::create!(TongitsHandResult {
        match_id: game_match.id,
        player_id: player.id,
        hand_number: seed.hand_number,
        is_winner: seed.is_winner,
        win_method: seed.win_method.map(|m| m.to_string()),
        is_burned: seed.is_burned,
        deadwood: seed.deadwood,
        turn_count: seed.turn_count,
        created_at: seed.created_at,
    })
    .await
}

async fn create_tongits_meld(
    game_match: &GameMatch,
    player: &Player,
    hand_number: i32,
    kind: &str,
    cards: &[&str],
    created_at: Timestamp,
) -> laravel::Result<TongitsMeld> {
    laravel::model::create!(TongitsMeld {
        match_id: game_match.id,
        player_id: player.id,
        hand_number,
        kind,
        size: cards.len() as i32,
        cards: hand_json(cards),
        created_at,
    })
    .await
}

#[laravel::test]
async fn tongits_stats_and_player_highlights_track_wins_burns_streaks_fastest_and_best_melds(
    app: Application,
) -> laravel::Result<()> {
    let base: Timestamp = "2026-12-22T15:00:00Z".parse().expect("valid timestamp");
    app.travel_to(base);

    let (alice, bob, carol, m1_id, m3_id) = app
        .scope(async || {
            let alice = Player::factory().create().await?;
            let bob = Player::factory().create().await?;
            let carol = Player::factory().create().await?;
            let room = create_room_for(&alice).await?;

            // Chronological completed Tongits Matches:
            // Yesterday (outside Today):
            //   M1 (10:00 yesterday): Alice wins by tongits in 4 turns. Bob burned. Alice has 4-of-a-kind Aces.
            //   M2 (11:00 yesterday): Alice wins by fight in 9 turns. Carol burned. Bob has 6-card Run (4S..9S).
            // Today (inside Today):
            //   M3 (13:00 today): Bob wins by tongits in 7 turns (Alice's streak broken at 2!).
            //                     Alice has 5-card Run (5H..9H) and 3-of-a-kind Kings (ignored by Best Melds).
            //   M4 (14:00 today): Alice wins by stock_out in 18 turns (Alice wins again -> streak is still 2!).
            //                     Carol burned. Carol has 4-of-a-kind 7s. Bob has 4-card Run (JC..KC.. wait 8D..JD).
            // Excluded:
            //   M_aborted (14:30 today): Carol wins by tongits in 1 turn, 7-card Run, burned Alice.
            //   M_active  (no ended_at): Active Tongits match with 1-turn tongits and 4-of-a-kind 2s.
            let t1 = laravel::now().minus(1.day()).minus(5.hours()).timestamp();
            let t2 = laravel::now().minus(1.day()).minus(4.hours()).timestamp();
            let t3 = laravel::now().minus(2.hours()).timestamp();
            let t4 = laravel::now().minus(1.hour()).timestamp();
            let t_aborted = laravel::now().minus(30.minutes()).timestamp();

            let m1 = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Completed,
                Some(&alice),
                Some(t1),
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m1,
                &alice,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("tongits"),
                    is_burned: false,
                    deadwood: 0,
                    turn_count: 4,
                    created_at: t1,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m1,
                &bob,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: true,
                    deadwood: 25,
                    turn_count: 4,
                    created_at: t1,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m1,
                &carol,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: false,
                    deadwood: 10,
                    turn_count: 4,
                    created_at: t1,
                },
            )
            .await?;
            create_tongits_meld(&m1, &alice, 1, "set", &["AC", "AS", "AH", "AD"], t1).await?;

            let m2 = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Completed,
                Some(&alice),
                Some(t2),
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m2,
                &alice,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("fight"),
                    is_burned: false,
                    deadwood: 3,
                    turn_count: 9,
                    created_at: t2,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m2,
                &bob,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: false,
                    deadwood: 12,
                    turn_count: 9,
                    created_at: t2,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m2,
                &carol,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: true,
                    deadwood: 30,
                    turn_count: 9,
                    created_at: t2,
                },
            )
            .await?;
            create_tongits_meld(&m2, &bob, 1, "run", &["4S", "5S", "6S", "7S", "8S", "9S"], t2).await?;

            let m3 = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Completed,
                Some(&bob),
                Some(t3),
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m3,
                &bob,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("tongits"),
                    is_burned: false,
                    deadwood: 0,
                    turn_count: 7,
                    created_at: t3,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m3,
                &alice,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: false,
                    deadwood: 8,
                    turn_count: 7,
                    created_at: t3,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m3,
                &carol,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: false,
                    deadwood: 14,
                    turn_count: 7,
                    created_at: t3,
                },
            )
            .await?;
            create_tongits_meld(&m3, &alice, 1, "run", &["5H", "6H", "7H", "8H", "9H"], t3).await?;
            create_tongits_meld(&m3, &alice, 1, "set", &["KC", "KS", "KH"], t3).await?;

            let m4 = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Completed,
                Some(&alice),
                Some(t4),
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m4,
                &alice,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("stock_out"),
                    is_burned: false,
                    deadwood: 5,
                    turn_count: 18,
                    created_at: t4,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m4,
                &bob,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: false,
                    deadwood: 11,
                    turn_count: 18,
                    created_at: t4,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m4,
                &carol,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: true,
                    deadwood: 22,
                    turn_count: 18,
                    created_at: t4,
                },
            )
            .await?;
            create_tongits_meld(&m4, &carol, 1, "set", &["7C", "7S", "7H", "7D"], t4).await?;
            create_tongits_meld(&m4, &bob, 1, "run", &["8D", "9D", "10D", "JD"], t4).await?;

            // Aborted & Active Tongits Matches -> MUST be excluded everywhere.
            let m_aborted = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Aborted,
                Some(&carol),
                Some(t_aborted),
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m_aborted,
                &carol,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("tongits"),
                    is_burned: false,
                    deadwood: 0,
                    turn_count: 1,
                    created_at: t_aborted,
                },
            )
            .await?;
            create_tongits_hand_result(
                &m_aborted,
                &alice,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: false,
                    win_method: None,
                    is_burned: true,
                    deadwood: 40,
                    turn_count: 1,
                    created_at: t_aborted,
                },
            )
            .await?;
            create_tongits_meld(
                &m_aborted,
                &carol,
                1,
                "run",
                &["2C", "3C", "4C", "5C", "6C", "7C", "8C"],
                t_aborted,
            )
            .await?;

            let m_active = create_match_with_seats(
                &room,
                GameKind::Tongits,
                MatchStatus::Active,
                None,
                None,
                &[&alice, &bob, &carol],
            )
            .await?;
            create_tongits_hand_result(
                &m_active,
                &bob,
                HandResultSeed {
                    hand_number: 1,
                    is_winner: true,
                    win_method: Some("tongits"),
                    is_burned: false,
                    deadwood: 0,
                    turn_count: 1,
                    created_at: t_aborted,
                },
            )
            .await?;
            create_tongits_meld(&m_active, &bob, 1, "set", &["2C", "2S", "2H", "2D"], t_aborted).await?;

            Ok::<_, laravel::Error>((alice, bob, carol, m1.id, m3.id))
        })
        .await?;

    // All-Time Tongits tab:
    // 4 completed matches, 2 tongits wins (M1 Alice 4 turns, M3 Bob 7 turns), 1 fight win (M2 Alice), 3 burns (Bob x1, Carol x2).
    // Fastest Tongits: #1 Alice M1 (4 turns), #2 Bob M3 (7 turns).
    // Best 4-of-a-kind sets: #1 Alice (4xA), #2 Carol (4x7). (3xK excluded!)
    // Longest Runs: #1 Bob (6-card 4S..9S), #2 Alice (5-card 5H..9H), #3 Bob (4-card 8D..JD). (7-card aborted run excluded!)
    app.get("/stats?period=all&tab=tongits")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("period", "all")
        .equals("tab", "tongits")
        .equals("tongits.summary.totalMatches", 4)
        .equals("tongits.summary.totalTongitsWins", 2)
        .equals("tongits.summary.totalFightWins", 1)
        .equals("tongits.summary.totalBurns", 3)
        .equals("tongits.summary.fastestTongitsTurns", 4)
        .has_count("tongits.leaderboard", 3)
        .first("tongits.leaderboard", |row| {
            row.equals("rank", 1)
                .equals("playerId", alice.id)
                .equals("matchesPlayed", 4)
                .equals("matchWins", 3)
                .equals("winRate", 75.0)
                .equals("tongitsWins", 1)
                .equals("fightWins", 1)
                .equals("stockOutWins", 1)
                .equals("timesBurned", 0)
                .equals("longestWinStreak", 2)
                .etc()
        })
        .scope("tongits.leaderboard.1", |row| {
            row.equals("rank", 2)
                .equals("playerId", bob.id)
                .equals("matchesPlayed", 4)
                .equals("matchWins", 1)
                .equals("winRate", 25.0)
                .equals("tongitsWins", 1)
                .equals("fightWins", 0)
                .equals("stockOutWins", 0)
                .equals("timesBurned", 1)
                .equals("longestWinStreak", 1)
                .etc()
        })
        .scope("tongits.leaderboard.2", |row| {
            row.equals("rank", 3)
                .equals("playerId", carol.id)
                .equals("matchesPlayed", 4)
                .equals("matchWins", 0)
                .equals("winRate", 0.0)
                .equals("tongitsWins", 0)
                .equals("fightWins", 0)
                .equals("stockOutWins", 0)
                .equals("timesBurned", 2)
                .equals("longestWinStreak", 0)
                .etc()
        })
        .has_count("tongits.fastestTongits", 2)
        .first("tongits.fastestTongits", |rec| {
            rec.equals("rank", 1)
                .equals("matchId", m1_id)
                .equals("turnCount", 4)
                .equals("playerId", alice.id)
                .etc()
        })
        .scope("tongits.fastestTongits.1", |rec| {
            rec.equals("rank", 2)
                .equals("matchId", m3_id)
                .equals("turnCount", 7)
                .equals("playerId", bob.id)
                .etc()
        })
        .has_count("tongits.bestSets", 2)
        .first("tongits.bestSets", |m| {
            m.equals("kind", "set")
                .equals("size", 4)
                .equals("playerId", alice.id)
                .has_count("cards", 4)
                .etc()
        })
        .scope("tongits.bestSets.1", |m| {
            m.equals("kind", "set")
                .equals("size", 4)
                .equals("playerId", carol.id)
                .has_count("cards", 4)
                .etc()
        })
        .has_count("tongits.longestRuns", 3)
        .first("tongits.longestRuns", |m| {
            m.equals("kind", "run")
                .equals("size", 6)
                .equals("playerId", bob.id)
                .has_count("cards", 6)
                .etc()
        })
        .scope("tongits.longestRuns.1", |m| {
            m.equals("kind", "run")
                .equals("size", 5)
                .equals("playerId", alice.id)
                .has_count("cards", 5)
                .etc()
        })
        .scope("tongits.longestRuns.2", |m| {
            m.equals("kind", "run")
                .equals("size", 4)
                .equals("playerId", bob.id)
                .has_count("cards", 4)
                .etc()
        });

    // Overall tab rolls up the 4 completed Tongits matches and excludes aborted/active.
    app.get("/stats?period=all&tab=overall")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("overall.summary.totalMatches", 4)
        .equals("overall.summary.tongitsMatches", 4)
        .has_count("overall.recentMatches", 4);

    // Today Tongits tab: only M3 (Bob tongits 7 turns) and M4 (Alice stock_out, Carol burned).
    // Streaks in Today are 1 for Bob and 1 for Alice.
    app.get("/stats?period=today&tab=tongits")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("period", "today")
        .equals("tongits.summary.totalMatches", 2)
        .equals("tongits.summary.totalTongitsWins", 1)
        .equals("tongits.summary.totalFightWins", 0)
        .equals("tongits.summary.totalBurns", 1)
        .equals("tongits.summary.fastestTongitsTurns", 7)
        .has_count("tongits.fastestTongits", 1)
        .first("tongits.fastestTongits", |rec| {
            rec.equals("matchId", m3_id)
                .equals("turnCount", 7)
                .equals("playerId", bob.id)
                .etc()
        })
        .first("tongits.leaderboard", |row| {
            row.equals("playerId", bob.id)
                .equals("matchWins", 1)
                .equals("tongitsWins", 1)
                .equals("longestWinStreak", 1)
                .etc()
        })
        .scope("tongits.leaderboard.1", |row| {
            row.equals("playerId", alice.id)
                .equals("matchWins", 1)
                .equals("stockOutWins", 1)
                .equals("longestWinStreak", 1)
                .etc()
        })
        .has_count("tongits.bestSets", 1)
        .first("tongits.bestSets", |m| {
            m.equals("playerId", carol.id).equals("size", 4).etc()
        })
        .has_count("tongits.longestRuns", 2)
        .first("tongits.longestRuns", |m| {
            m.equals("playerId", alice.id).equals("size", 5).etc()
        });

    // Player profile All-Time highlights for Alice: bestMeld prefers 5-card run over 4-of-a-kind set!
    app.get(format!("/players/{}", alice.id))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tongitsHighlights.matchesPlayed", 4)
        .equals("tongitsHighlights.wins", 3)
        .equals("tongitsHighlights.winRate", 75.0)
        .equals("tongitsHighlights.tongitsWins", 1)
        .equals("tongitsHighlights.fightWins", 1)
        .equals("tongitsHighlights.timesBurned", 0)
        .equals("tongitsHighlights.longestWinStreak", 2)
        .equals("tongitsHighlights.fastestTongitsTurns", 4)
        .equals("tongitsHighlights.bestMeld.kind", "run")
        .equals("tongitsHighlights.bestMeld.size", 5)
        .has_count("tongitsHighlights.bestMeld.cards", 5);

    // Player profile Today highlights for Bob: fastest Tongits = 7, bestMeld = 4-card run.
    app.get(format!("/players/{}?period=today", bob.id))
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tongitsHighlights.matchesPlayed", 2)
        .equals("tongitsHighlights.wins", 1)
        .equals("tongitsHighlights.tongitsWins", 1)
        .equals("tongitsHighlights.timesBurned", 0)
        .equals("tongitsHighlights.longestWinStreak", 1)
        .equals("tongitsHighlights.fastestTongitsTurns", 7)
        .equals("tongitsHighlights.bestMeld.kind", "run")
        .equals("tongitsHighlights.bestMeld.size", 4)
        .has_count("tongitsHighlights.bestMeld.cards", 4);

    // Advancing past UTC midnight clears Today Tongits stats.
    app.travel(10.hours());
    app.get("/stats?period=today&tab=tongits")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tongits.summary.totalMatches", 0)
        .equals("tongits.summary.totalTongitsWins", 0)
        .equals("tongits.summary.totalFightWins", 0)
        .equals("tongits.summary.totalBurns", 0)
        .equals("tongits.summary.fastestTongitsTurns", serde_json::Value::Null)
        .has_count("tongits.leaderboard", 0)
        .has_count("tongits.fastestTongits", 0)
        .has_count("tongits.bestSets", 0)
        .has_count("tongits.longestRuns", 0);

    Ok(())
}
