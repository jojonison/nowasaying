use std::collections::VecDeque;
use std::fs;
use std::sync::{Arc, Mutex};

use app::events::MatchUpdated;
use app::games::wordy::{RackGenerator, Wordlist, WordlistService};
use app::models::{GameMatch, MatchStatus, Player, Room, Seat, SeatOutcome, SeatStatus, WordySubmission};
use laravel::broadcast;
use laravel::testing::prelude::*;

struct SequenceRackGenerator {
    racks: Mutex<VecDeque<Vec<char>>>,
    fallback: Vec<char>,
}

impl SequenceRackGenerator {
    fn single(rack: Vec<char>) -> Arc<dyn RackGenerator> {
        Arc::new(Self {
            racks: Mutex::new(VecDeque::new()),
            fallback: rack,
        })
    }

    fn sequence(racks: Vec<Vec<char>>) -> Arc<dyn RackGenerator> {
        let fallback = racks.last().cloned().unwrap_or_default();
        Arc::new(Self {
            racks: Mutex::new(racks.into()),
            fallback,
        })
    }
}

impl RackGenerator for SequenceRackGenerator {
    fn generate(&self, _size: usize) -> Vec<char> {
        self.racks
            .lock()
            .expect("rack queue lock")
            .pop_front()
            .unwrap_or_else(|| self.fallback.clone())
    }
}

fn fixed_wordlist(words: &[&str]) -> Arc<dyn Wordlist> {
    Arc::new(WordlistService::from_words(words.iter().copied()))
}

async fn create_room_and_players(app: &Application, count: usize) -> laravel::Result<(String, Vec<Player>)> {
    let players = app
        .scope(async || {
            let mut created = Vec::with_capacity(count);
            for _ in 0..count {
                created.push(Player::factory().create().await?);
            }
            Ok::<_, laravel::Error>(created)
        })
        .await?;

    let code = app
        .post("/rooms")
        .acting_as(&players[0])
        .await
        .header("location")
        .expect("redirect to room")
        .rsplit('/')
        .next()
        .expect("room code")
        .to_string();

    for p in players.iter().skip(1) {
        app.travel(1.seconds());
        app.get(format!("/rooms/{code}")).acting_as(p).await.assert_ok();
    }

    Ok((code, players))
}

async fn launch_wordy_with_settings(
    app: &Application,
    host: &Player,
    code: &str,
    rack_size: u8,
    round_seconds: u16,
    target_wins: u8,
) -> laravel::Result<u64> {
    app.patch(format!("/rooms/{code}/settings"))
        .acting_as(host)
        .json(json!({
            "selected_game": "wordy",
            "settings": {
                "wordy": {
                    "rack_size": rack_size,
                    "round_seconds": round_seconds,
                    "target_wins": target_wins
                }
            }
        }))
        .await
        .assert_redirect();

    app.post(format!("/rooms/{code}/matches"))
        .acting_as(host)
        .await
        .assert_redirect();

    let match_id = app
        .scope(async || {
            let room = Room::query().filter(Room::code.eq(code)).first_or_fail().await?;
            Ok::<_, laravel::Error>(room.active_match().await?.expect("active match").id)
        })
        .await?;
    Ok(match_id)
}

#[laravel::test]
async fn boot_loads_bundled_enable1_wordlist(app: Application) -> laravel::Result<()> {
    let wordlist = app.resolve::<dyn Wordlist>().await;
    assert!(
        wordlist.len() >= 170_000,
        "expected ENABLE1 (>=170k words), got {}",
        wordlist.len()
    );
    assert!(wordlist.contains("apple"));
    assert!(wordlist.contains("zyzzyva"));
    Ok(())
}

#[laravel::test]
async fn boot_loads_custom_drop_in_txt_wordlists_from_configured_dir() -> laravel::Result<()> {
    let dir = std::env::temp_dir().join(format!("nowasaying-wordy-boot-{}", laravel::str::uuid()));
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("base.txt"), "salita\n").expect("write base");
    fs::write(dir.join("custom.txt"), "laro\ntambay\n").expect("write custom");

    let dir_str = dir.to_string_lossy().to_string();
    let app = app::testing::configure()
        .with_envs([("WORDY_WORDLISTS_DIR", dir_str.as_str())])
        .create();

    let wordlist = app.resolve::<dyn Wordlist>().await;
    assert!(wordlist.contains("salita"));
    assert!(wordlist.contains("laro"));
    assert!(wordlist.contains("tambay"));
    assert!(!wordlist.contains("apple"));

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[laravel::test]
async fn submissions_stay_hidden_from_opponents_spectators_and_broadcasts_until_reveal(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.swap_as(fixed_wordlist(&["crates", "roast", "cat"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let spectator = app.scope(async || Player::factory().create().await).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    let submit_res = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "SECRETWORD", "lock": false }))
        .await;
    submit_res.assert_ok();
    let submit_body = submit_res.json();
    assert_eq!(submit_body["outcome"], "saved");
    assert_eq!(submit_body["mySubmission"]["word"], "secretword");
    assert_eq!(submit_body["mySubmission"]["locked"], false);

    // Broadcast payload must NEVER contain the unrevealed word.
    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        let dumped = event.payload.to_string().to_lowercase();
        event.channels == [format!("presence-rooms.{code}")]
            && event.payload["reason"] == "submission_saved"
            && !dumped.contains("secretword")
    });

    // Submitting Player sees their own draft.
    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch.game", "wordy")
        .equals("activeMatch.state.submittedCount", 1)
        .equals("activeMatch.mySubmission.word", "secretword")
        .equals("activeMatch.mySubmission.locked", false);

    // Opponent MUST NOT see Player 1's word anywhere in page props.
    let p2_res = app.get(format!("/rooms/{code}")).acting_as(&players[1]).await;
    p2_res.assert_ok();
    let p2_text = p2_res.text().to_lowercase();
    assert!(
        !p2_text.contains("secretword"),
        "opponent response leaked unrevealed submission"
    );
    p2_res
        .assert_inertia()
        .equals("activeMatch.state.submittedCount", 1)
        .equals("activeMatch.mySubmission", serde_json::Value::Null);

    // Spectator joins mid-match and MUST NOT see unrevealed words, and gets 403 on submit/ready.
    let spec_res = app.get(format!("/rooms/{code}")).acting_as(&spectator).await;
    spec_res.assert_ok();
    assert!(
        !spec_res.text().to_lowercase().contains("secretword"),
        "spectator response leaked unrevealed submission"
    );
    spec_res
        .assert_inertia()
        .equals("myRole", "spectator")
        .equals("activeMatch.mySubmission", serde_json::Value::Null);

    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&spectator)
        .json(json!({ "word": "cat", "lock": true }))
        .await
        .assert_forbidden();

    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/ready"))
        .acting_as(&spectator)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn edit_lock_grace_window_and_late_submission_rejection(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat", "roast", "crates"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    // Player 0 edits freely then locks in early; post-lock edits are ignored.
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "cat", "lock": false }))
        .await
        .assert_ok();

    let locked = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "roast", "lock": true }))
        .await;
    assert_eq!(locked.json()["outcome"], "locked");

    let after_lock = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "crates", "lock": false }))
        .await;
    assert_eq!(after_lock.json()["outcome"], "ignored_already_locked");
    assert_eq!(after_lock.json()["mySubmission"]["word"], "roast");

    // Advance 10.5s (0.5s past round_ends_at, inside 1s grace window) -> Player 1 autosubmit accepted!
    app.travel(10_500.milliseconds());
    let in_grace = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "cat", "lock": false }))
        .await;
    assert_eq!(in_grace.json()["accepted"], true);
    assert_eq!(in_grace.json()["outcome"], "saved");

    // Advance another 1s (11.5s total, past grace window) -> late edit ignored & round reveals keeping "cat"!
    app.travel(1_000.milliseconds());
    let late = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "crates", "lock": true }))
        .await;
    assert_eq!(late.json()["accepted"], false);
    assert_eq!(late.json()["outcome"], "ignored_late");

    // Reveal reflects Player 0 winning with "roast" (5) over Player 1's grace-accepted "cat" (3).
    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch.state.phase", "between_rounds")
        .equals("activeMatch.state.lastRound.winnerPlayerId", players[0].id)
        .equals("activeMatch.state.lastRound.winningWord", "roast")
        .equals("activeMatch.state.lastRound.isTied", false);

    let saved_words = app
        .scope(async || {
            WordySubmission::query()
                .filter(WordySubmission::match_id.eq(match_id))
                .order_by(WordySubmission::word.asc())
                .get()
                .await
        })
        .await?;
    assert_eq!(saved_words.len(), 2);
    assert_eq!(saved_words[0].word, "cat");
    assert!(saved_words[0].is_valid);
    assert!(!saved_words[0].is_winner);
    assert_eq!(saved_words[1].word, "roast");
    assert!(saved_words[1].is_valid);
    assert!(saved_words[1].is_winner);

    Ok(())
}

#[laravel::test]
async fn reveals_validate_single_use_tiles_min_len_and_award_zero_on_tied_rounds(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["a", "star", "rats", "carrot"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    // Round 1: Tied longest ("star" vs "rats") -> Tied Round, 0 points.
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "star", "lock": true }))
        .await
        .assert_ok();
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "rats", "lock": true }))
        .await
        .assert_ok();

    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch.state.phase", "between_rounds")
        .equals("activeMatch.state.lastRound.isTied", true)
        .equals("activeMatch.state.lastRound.tieReason", "tied_longest")
        .equals("activeMatch.state.lastRound.winnerPlayerId", serde_json::Value::Null)
        .equals(&format!("activeMatch.state.scores.{}", players[0].id), 0)
        .equals(&format!("activeMatch.state.scores.{}", players[1].id), 0);

    // Advance via 8s auto-start countdown!
    app.travel(8.seconds());
    let sync_res = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/sync"))
        .acting_as(&players[0])
        .await;
    sync_res.assert_ok();
    assert_eq!(sync_res.json()["changed"], true);
    assert_eq!(sync_res.json()["roundNumber"], 2);

    // Round 2: One invalid (reuses 'R' in "carrot") + one too short ("a") -> Tied Round (no valid words).
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "carrot", "lock": true }))
        .await
        .assert_ok();
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "a", "lock": true }))
        .await
        .assert_ok();

    let res = app.get(format!("/rooms/{code}")).acting_as(&players[0]).await;
    res.assert_ok()
        .assert_inertia()
        .equals("activeMatch.state.lastRound.isTied", true)
        .equals("activeMatch.state.lastRound.tieReason", "no_valid_words")
        .equals(&format!("activeMatch.state.scores.{}", players[0].id), 0)
        .equals(&format!("activeMatch.state.scores.{}", players[1].id), 0);

    let r2_results = app
        .scope(async || {
            WordySubmission::query()
                .filter(WordySubmission::match_id.eq(match_id) & WordySubmission::round_number.eq(2))
                .order_by(WordySubmission::word.asc())
                .get()
                .await
        })
        .await?;
    assert_eq!(r2_results.len(), 2);
    assert_eq!(r2_results[0].word, "a");
    assert!(!r2_results[0].is_valid);
    assert_eq!(r2_results[1].word, "carrot");
    assert!(!r2_results[1].is_valid);

    Ok(())
}

#[laravel::test]
async fn ready_advances_early_and_target_wins_completes_match_and_updates_seats(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat", "roast", "crates"]));
    app.swap_as(SequenceRackGenerator::sequence(vec![
        vec!['C', 'A', 'T', 'S', 'E', 'R', 'O'],
        vec!['C', 'A', 'T', 'S', 'E', 'R', 'O'],
    ]));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 2).await?;

    // Round 1 win for Player 0 ("roast" vs "cat").
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "roast", "lock": true }))
        .await
        .assert_ok();
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "cat", "lock": true }))
        .await
        .assert_ok();

    // Both Players click Ready well before 8s countdown -> starts round 2 immediately.
    let r1 = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/ready"))
        .acting_as(&players[0])
        .await;
    assert_eq!(r1.json()["phase"], "between_rounds");
    let r2 = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/ready"))
        .acting_as(&players[1])
        .await;
    assert_eq!(r2.json()["phase"], "playing");
    assert_eq!(r2.json()["roundNumber"], 2);

    // Round 2 win for Player 0 ("crates" vs "roast") -> hits target 2 and completes Match!
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "crates", "lock": true }))
        .await
        .assert_ok();
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "roast", "lock": true }))
        .await
        .assert_ok();

    let (completed_match, seats) = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            let seats = m.seats_in_order().await?;
            Ok::<_, laravel::Error>((m, seats))
        })
        .await?;
    assert_eq!(completed_match.status, MatchStatus::Completed);
    assert_eq!(completed_match.winner_player_id, Some(players[0].id));
    assert!(completed_match.ended_at.is_some());

    let p0_seat = seats.iter().find(|s| s.player_id == players[0].id).unwrap();
    let p1_seat = seats.iter().find(|s| s.player_id == players[1].id).unwrap();
    assert_eq!(p0_seat.placement, Some(1));
    assert_eq!(p0_seat.outcome, Some(SeatOutcome::Win));
    assert_eq!(p1_seat.placement, Some(2));
    assert_eq!(p1_seat.outcome, Some(SeatOutcome::Loss));

    let completion_events = broadcasts
        .broadcasted::<MatchUpdated>()
        .into_iter()
        .filter(|event| {
            event.channels == [format!("presence-rooms.{code}")]
                && event.payload["status"] == "completed"
                && event.payload["reason"] == "completed"
        })
        .count();
    assert_eq!(
        completion_events, 1,
        "expected exactly one MatchUpdated broadcast on Wordy completion"
    );

    // Room returns to idle (activeMatch null) with lastCompletedMatch standings.
    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch", serde_json::Value::Null)
        .equals("lastCompletedMatch.game", "wordy")
        .equals("lastCompletedMatch.matchId", match_id)
        .equals("lastCompletedMatch.state.winnerPlayerId", players[0].id);

    // End-to-end Wordy Match -> Stats verification.
    app.get("/stats?tab=wordy")
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("wordy.summary.totalMatches", 1)
        .equals("wordy.summary.totalSubmissions", 4)
        .equals("wordy.summary.totalValidSubmissions", 4)
        .first("wordy.topLongestWords", |row| {
            row.equals("word", "crates").equals("playerId", players[0].id).etc()
        });

    app.get(format!("/players/{}", players[0].id))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("wordyHighlights.matchesPlayed", 1)
        .equals("wordyHighlights.matchWins", 1)
        .equals("wordyHighlights.roundWins", 2)
        .equals("wordyHighlights.longestValidWord", "crates")
        .equals("wordyHighlights.validAccuracyPct", 100.0);

    Ok(())
}

#[laravel::test]
async fn forfeited_wordy_seat_cannot_submit_and_remaining_players_advance(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat", "roast"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 3).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    let seats = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            m.seats_in_order().await
        })
        .await?;
    let p2_seat = seats.iter().find(|s| s.player_id == players[2].id).unwrap();

    // Two players lock in, third is forfeited -> round resolves immediately!
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[0])
        .json(json!({ "word": "roast", "lock": true }))
        .await
        .assert_ok();
    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[1])
        .json(json!({ "word": "cat", "lock": true }))
        .await
        .assert_ok();

    app.post(format!("/rooms/{code}/seats/{}/forfeit", p2_seat.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let forfeited = app.scope(async || Seat::find_or_fail(p2_seat.id).await).await?;
    assert_eq!(forfeited.status, SeatStatus::Forfeited);

    app.post(format!("/rooms/{code}/matches/{match_id}/wordy/submission"))
        .acting_as(&players[2])
        .json(json!({ "word": "roast", "lock": true }))
        .await
        .assert_forbidden();

    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("activeMatch.state.phase", "between_rounds")
        .equals("activeMatch.state.lastRound.winnerPlayerId", players[0].id);

    Ok(())
}

#[laravel::test]
async fn wordy_forfeit_completing_match_broadcasts_match_updated_once(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    let seats = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            m.seats_in_order().await
        })
        .await?;
    let p1_seat = seats.iter().find(|s| s.player_id == players[1].id).unwrap();

    let before = broadcasts
        .broadcasted::<app::events::MatchUpdated>()
        .into_iter()
        .filter(|e| e.payload["match_id"] == match_id)
        .count();

    app.post(format!("/rooms/{code}/seats/{}/forfeit", p1_seat.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let after = broadcasts
        .broadcasted::<app::events::MatchUpdated>()
        .into_iter()
        .filter(|e| e.payload["match_id"] == match_id)
        .count();
    assert_eq!(after - before, 1, "expected exactly one MatchUpdated broadcast");

    Ok(())
}

#[laravel::test]
async fn sync_and_room_view_expose_server_now_ms_for_clock_skew_adjustment(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;
    let expected_now_ms = app
        .scope(async || Ok::<_, laravel::Error>(laravel::now().timestamp().as_millisecond()))
        .await?;

    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("serverNowMs", expected_now_ms);

    let sync_res = app
        .post(format!("/rooms/{code}/matches/{match_id}/wordy/sync"))
        .acting_as(&players[0])
        .json(json!({}))
        .await;
    sync_res.assert_ok();
    let body: serde_json::Value = sync_res.json();
    assert_eq!(body["changed"], false);
    assert_eq!(body["serverNowMs"], expected_now_ms);

    Ok(())
}

#[laravel::test]
async fn forfeiting_down_to_one_player_in_round_one_completes_match_with_standings_and_null_last_round(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    let seats = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            m.seats_in_order().await
        })
        .await?;
    let p1_seat = seats.iter().find(|s| s.player_id == players[1].id).unwrap();

    app.post(format!("/rooms/{code}/seats/{}/forfeit", p1_seat.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let done = app.scope(async || GameMatch::find_or_fail(match_id).await).await?;
    assert_eq!(done.status, MatchStatus::Completed);
    assert_eq!(done.winner_player_id, Some(players[0].id));
    assert!(done.state["public"]["lastRound"].is_null());

    app.get(format!("/rooms/{code}"))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("lastCompletedMatch.game", "wordy")
        .equals("lastCompletedMatch.state.phase", "completed")
        .equals("lastCompletedMatch.state.winnerPlayerId", players[0].id)
        .equals("lastCompletedMatch.state.lastRound", serde_json::Value::Null)
        .has_count("lastCompletedMatch.state.standings", 2);

    Ok(())
}

#[laravel::test]
async fn host_skip_is_rejected_for_wordy_matches(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    app.swap_as(fixed_wordlist(&["cat"]));
    app.swap_as(SequenceRackGenerator::single(vec!['C', 'A', 'T', 'S', 'E', 'R', 'O']));

    let (code, players) = create_room_and_players(&app, 2).await?;
    let match_id = launch_wordy_with_settings(&app, &players[0], &code, 7, 10, 3).await?;

    let seats = app
        .scope(async || {
            let m = GameMatch::find_or_fail(match_id).await?;
            m.seats_in_order().await
        })
        .await?;

    app.post(format!("/rooms/{code}/seats/{}/skip", seats[0].id))
        .acting_as(&players[0])
        .await
        .assert_status(422);

    Ok(())
}
