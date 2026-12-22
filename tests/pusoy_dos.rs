use std::sync::Arc;

use app::events::MatchUpdated;
use app::games::cards::{Card, DeckShuffler, FixedDeckShuffler, standard_deck};
use app::games::pusoy_dos::PusoyDosState;
use app::models::{GameKind, GameMatch, MatchStatus, Player, PusoyDosHand, Room, Seat, SeatOutcome, SeatStatus};
use laravel::broadcast;
use laravel::testing::prelude::*;
use serde_json::json;

fn card(code: &str) -> Card {
    Card::parse_code(code).unwrap_or_else(|| panic!("invalid card code: {code}"))
}

fn card_json(codes: &[&str]) -> serde_json::Value {
    json!({
        "cards": codes.iter().map(|c| {
            let parsed = card(c);
            json!({ "rank": parsed.rank, "suit": parsed.suit })
        }).collect::<Vec<_>>()
    })
}

/// Builds a 52-card deck where each seat's slice of cards is dealt round-robin,
/// and any remaining cards not listed are placed at the end as Excluded Cards.
fn build_deck(seat_hands: &[&[&str]]) -> Vec<Card> {
    let player_count = seat_hands.len();
    let max_len = seat_hands.iter().map(|h| h.len()).max().unwrap_or(0);
    let mut used = std::collections::HashSet::new();
    let mut dealt = Vec::new();

    for card_idx in 0..max_len {
        for hand in seat_hands {
            let c = card(hand[card_idx]);
            assert!(used.insert(c), "duplicate card {c} in test deck");
            dealt.push(c);
        }
    }

    for c in standard_deck() {
        if used.insert(c) {
            dealt.push(c);
        }
    }
    assert_eq!(dealt.len(), 52);
    assert!(player_count >= 2);
    dealt
}

async fn setup_room_with_players(app: &Application, count: usize) -> laravel::Result<(Room, Vec<Player>)> {
    let players = app
        .scope(async || {
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                list.push(Player::factory().create().await?);
            }
            Ok::<_, laravel::Error>(list)
        })
        .await?;

    let host = &players[0];
    let create_res = app.post("/rooms").acting_as(host).await;
    let code = create_res
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("code")
        .to_string();

    for joiner in &players[1..] {
        app.get(format!("/rooms/{code}")).acting_as(joiner).await.assert_ok();
    }

    app.patch(format!("/rooms/{code}/settings"))
        .acting_as(host)
        .json(json!({ "selected_game": "pusoy_dos" }))
        .await
        .assert_redirect();

    let room = app
        .scope(async || Room::query().filter(Room::code.eq(&code)).first_or_fail().await)
        .await?;
    Ok((room, players))
}

async fn active_match_and_seats(app: &Application, room_id: u64) -> laravel::Result<(GameMatch, Vec<Seat>)> {
    app.scope(async || {
        let gm = GameMatch::query()
            .filter(GameMatch::room_id.eq(room_id) & GameMatch::status.eq(MatchStatus::Active))
            .first_or_fail()
            .await?;
        let seats = gm.seats_in_order().await?;
        Ok::<_, laravel::Error>((gm, seats))
    })
    .await
}

#[laravel::test]
async fn three_of_clubs_excluded_opening_lead_and_hidden_hands(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, players) = setup_room_with_players(&app, 3).await?;
    let spectator = app.scope(async || Player::factory().create().await).await?;

    // 3 players get 13 cards each; remaining 13 (including 3C!) are Excluded Cards.
    // Seat 1 (players[1]) gets 3S as lowest card in play.
    let seat0 = [
        "4C", "5C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "2C", "2S",
    ];
    let seat1 = [
        "3S", "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2H",
    ];
    let seat2 = [
        "3H", "4H", "5H", "6H", "7H", "8H", "9H", "10H", "JH", "QH", "KH", "AH", "2D",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, seats) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(gm.game, GameKind::PusoyDos);
    assert_eq!(gm.current_seat_id, Some(seats[1].id));

    let state: PusoyDosState = serde_json::from_value(gm.state.clone()).expect("valid state");
    assert_eq!(state.public.excluded_cards.len(), 13);
    assert!(state.public.excluded_cards.contains(&card("3C")));
    assert_eq!(state.public.opening_card, card("3S"));

    // Broadcast payload must never contain private hands.
    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        let s = event.payload.to_string();
        event.payload["match_id"] == gm.id && !s.contains("hands") && !s.contains("private")
    });

    // Spectator joins mid-match and sees NO private hand.
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&spectator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .equals("activeMatch.game", "pusoy_dos")
        .satisfies("activeMatch.myHand", |hand: serde_json::Value| hand.is_null())
        .satisfies("activeMatch.state", |st: serde_json::Value| {
            st.get("excludedCards").and_then(|v| v.as_array()).map(|a| a.len()) == Some(13)
                && st.get("hands").is_none()
                && st.get("private").is_none()
        });

    // Opponent (players[0]) sees ONLY their own 13 cards, never seat1's 3S.
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("activeMatch.myHand", |hand: Vec<Card>| {
            hand.len() == 13 && hand.contains(&card("4C")) && !hand.contains(&card("3S"))
        });

    let outsider = app.scope(async || Player::factory().create().await).await?;
    let room_url = format!("/rooms/{}", room.code);

    // Non-member, wrong seat & Spectator cannot play or pass (403).
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&outsider)
        .json(card_json(&["3S"]))
        .await
        .assert_status(403);
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["4C"]))
        .await
        .assert_status(403);
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&spectator)
        .json(card_json(&["3S"]))
        .await
        .assert_status(403);

    // Starter cannot pass while holding opening Control.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .from(&room_url)
        .await
        .assert_redirect_back_with_errors(&["pass"]);

    // Starter MUST include 3S in the opening play (JSON request returns 422 validation error).
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[1])
        .json(card_json(&["4S"]))
        .await
        .assert_status(422);

    // Opening play with 3S succeeds and advances turn to seat 2.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[1])
        .json(card_json(&["3S"]))
        .await
        .assert_redirect();

    let (gm_after, _) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(gm_after.current_seat_id, Some(seats[2].id));

    Ok(())
}

#[laravel::test]
async fn free_reentry_passing_allows_playing_again_before_trick_clears(app: Application) -> laravel::Result<()> {
    let (room, players) = setup_room_with_players(&app, 3).await?;

    let seat0 = [
        "3C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "2C", "3H", "3D",
    ];
    let seat1 = [
        "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2S", "4H",
    ];
    let seat2 = [
        "4D", "5D", "6D", "7D", "8D", "9D", "10D", "JD", "QD", "KD", "AD", "2D", "5H",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, seats) = active_match_and_seats(&app, room.id).await?;

    // Seat 0 leads 3C.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();

    // Seat 1 passes (first pass — trick does NOT clear!).
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();

    // Seat 2 beats with 4D (resets consecutive pass streak!).
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[2])
        .json(card_json(&["4D"]))
        .await
        .assert_redirect();

    // Seat 0 passes.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    // Seat 1 re-enters after passing earlier and plays 5S!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[1])
        .json(card_json(&["5S"]))
        .await
        .assert_redirect();

    // Seat 2 passes, Seat 0 passes -> ALL other active seats passed consecutively after Seat 1's play -> Trick clears!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm_after, _) = active_match_and_seats(&app, room.id).await?;
    let st: PusoyDosState = serde_json::from_value(gm_after.state).expect("state");
    assert!(st.public.trick.is_none(), "trick should clear after all others pass");
    assert_eq!(st.public.control_seat_id, Some(seats[1].id));
    assert_eq!(gm_after.current_seat_id, Some(seats[1].id));

    let room_url = format!("/rooms/{}", room.code);
    // Seat 1 holds free Control and cannot pass.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .from(&room_url)
        .await
        .assert_redirect_back_with_errors(&["pass"]);

    Ok(())
}

#[laravel::test]
async fn host_skip_clears_trick_and_forfeit_completes_two_player_match(app: Application) -> laravel::Result<()> {
    let (room, players) = setup_room_with_players(&app, 3).await?;

    let seat0 = [
        "3C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "2C", "3H", "3D",
    ];
    let seat1 = [
        "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2S", "4H",
    ];
    let seat2 = [
        "4D", "5D", "6D", "7D", "8D", "9D", "10D", "JD", "QD", "KD", "AD", "2D", "5H",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, seats) = active_match_and_seats(&app, room.id).await?;

    // Seat 0 leads 3C.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();

    // Seat 1 passes.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();

    // Host skips Seat 2 -> completes pass cycle, trick clears, Control returns to Seat 0!
    app.post(format!("/rooms/{}/seats/{}/skip", room.code, seats[2].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm_after_skip, _) = active_match_and_seats(&app, room.id).await?;
    let st: PusoyDosState = serde_json::from_value(gm_after_skip.state).expect("state");
    assert!(st.public.trick.is_none());
    assert_eq!(gm_after_skip.current_seat_id, Some(seats[0].id));

    // Host forfeits Seat 2, then forfeits Seat 1 -> Seat 0 wins immediately.
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats[2].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats[1].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let completed = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(completed.status, MatchStatus::Completed);
    assert_eq!(completed.winner_player_id, Some(players[0].id));

    let updated_seats = app.scope(async || completed.seats_in_order().await).await?;
    assert_eq!(updated_seats[0].placement, Some(1));
    assert_eq!(updated_seats[0].outcome, Some(SeatOutcome::Win));
    assert_eq!(updated_seats[0].cards_remaining, Some(12));
    assert_eq!(updated_seats[1].status, SeatStatus::Forfeited);
    assert_eq!(updated_seats[2].status, SeatStatus::Forfeited);

    Ok(())
}

#[laravel::test]
async fn full_match_completion_ranks_remaining_players_and_persists_five_card_hands(
    app: Application,
) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, players) = setup_room_with_players(&app, 3).await?;

    // Give seat0 a 5-card Straight (3C-4S-5H-6D-7C), a 5-card Royal Flush (10S-JS-QS-KS-AS), and a Triple (9C-9S-9H).
    // Give seat1 and seat2 losing hands so they pass cleanly.
    // Tiebreak check: both seat1 and seat2 keep 13 cards; seat2's highest card is 2C < seat1's 2D!
    let seat0 = [
        "3C", "4S", "5H", "6D", "7C", "9C", "9S", "9H", "10S", "JS", "QS", "KS", "AS",
    ];
    let seat1 = [
        "3S", "4C", "5C", "6C", "8C", "10C", "JC", "QC", "KC", "AC", "2D", "3D", "4D",
    ];
    let seat2 = [
        "3H", "4H", "5D", "6H", "7H", "8H", "10H", "JH", "QH", "KH", "AH", "2C", "2H",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, seats) = active_match_and_seats(&app, room.id).await?;

    // 1. Seat 0 opens with 5-card Straight (includes 3C!).
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["3C", "4S", "5H", "6D", "7C"]))
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();

    // 2. Seat 0 has Control again, leads Triple 9s.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["9C", "9S", "9H"]))
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();

    // 3. Seat 0 finishes with Royal Flush of Spades!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["10S", "JS", "QS", "KS", "AS"]))
        .await
        .assert_redirect();

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.payload["match_id"] == gm.id && event.payload["status"] == "completed"
    });

    let completed = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(completed.status, MatchStatus::Completed);
    assert_eq!(completed.winner_player_id, Some(players[0].id));
    assert!(completed.ended_at.is_some());

    let final_seats = app.scope(async || completed.seats_in_order().await).await?;
    // Seat 0: 0 cards (1st, win). Seat 2: 13 cards, highest 2H (2nd). Seat 1: 13 cards, highest 2D (3rd).
    assert_eq!(final_seats[0].placement, Some(1));
    assert_eq!(final_seats[0].outcome, Some(SeatOutcome::Win));
    assert_eq!(final_seats[0].cards_remaining, Some(0));
    assert_eq!(final_seats[2].placement, Some(2));
    assert_eq!(final_seats[2].outcome, Some(SeatOutcome::Loss));
    assert_eq!(final_seats[2].cards_remaining, Some(13));
    assert_eq!(final_seats[1].placement, Some(3));
    assert_eq!(final_seats[1].outcome, Some(SeatOutcome::Loss));
    assert_eq!(final_seats[1].cards_remaining, Some(13));
    assert_eq!(final_seats[0].id, seats[0].id);

    // Played 5-card hands are persisted with rank_score ordered correctly!
    let hands = app
        .scope(async || {
            PusoyDosHand::query()
                .filter(PusoyDosHand::match_id.eq(gm.id))
                .order_by(PusoyDosHand::rank_score.desc())
                .get()
                .await
        })
        .await?;
    assert_eq!(hands.len(), 2);
    assert_eq!(hands[0].category, "royal_flush");
    assert_eq!(hands[0].player_id, players[0].id);
    assert_eq!(hands[1].category, "straight");
    assert!(hands[0].rank_score > hands[1].rank_score);

    // Room view returns completed standings banner while back in the Room!
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[1])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .equals("activeMatch", serde_json::Value::Null)
        .satisfies("lastCompletedMatch", |c: serde_json::Value| {
            c["game"] == "pusoy_dos"
                && c["matchId"] == gm.id
                && c["winnerPlayerId"] == players[0].id
                && c["standings"].as_array().map(|a| a.len()) == Some(3)
        });

    // End-to-end stats integration check reading relational seats.cards_remaining!
    app.get("/stats?tab=pusoy_dos")
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Stats/Index")
        .equals("pusoyDos.summary.totalMatches", 1)
        .equals("pusoyDos.summary.totalFiveCardHands", 2)
        .equals("pusoyDos.summary.avgCardsRemainingOnLoss", 13.0)
        .first("pusoyDos.topBestHands", |row| {
            row.equals("category", "royal_flush")
                .equals("playerId", players[0].id)
                .etc()
        });

    app.get(format!("/players/{}", players[1].id))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pusoyDosHighlights.matchesPlayed", 1)
        .equals("pusoyDosHighlights.wins", 0)
        .equals("pusoyDosHighlights.avgCardsRemainingOnLoss", 13.0);

    Ok(())
}

#[laravel::test]
async fn host_toggles_all_four_rules_and_bombs_work_when_enabled(app: Application) -> laravel::Result<()> {
    let (room, players) = setup_room_with_players(&app, 3).await?;

    let seat0_c = [
        "3C", "2C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "3D", "3S", "6D", "7D",
    ];
    let seat1_c = [
        "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2S", "2D",
    ];
    let seat2_c = [
        "10H", "JH", "QH", "KH", "AH", "4C", "4H", "4D", "5H", "5D", "5C", "6H", "7H",
    ];
    let deck_c = build_deck(&[&seat0_c, &seat1_c, &seat2_c]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_c.clone())) as Arc<dyn DeckShuffler>);

    // Launch with default rules (bombs_enabled: false) -> Straight Flush bomb rejected with 422!
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm_default, _) = active_match_and_seats(&app, room.id).await?;
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_default.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm_default.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm_default.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_default.id))
        .acting_as(&players[0])
        .json(card_json(&["2C"]))
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_default.id))
        .acting_as(&players[1])
        .json(card_json(&["4S", "5S", "6S", "7S", "8S"]))
        .await
        .assert_status(422);
    app.post(format!("/rooms/{}/matches/{}/abort", room.code, gm_default.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    // Host toggles all 4 rules via PATCH /rooms/{code}/settings!
    app.patch(format!("/rooms/{}/settings", room.code))
        .acting_as(&players[0])
        .json(json!({
            "selected_game": "pusoy_dos",
            "settings": {
                "pusoy_dos": {
                    "flush_tiebreak": "suit_first",
                    "straight_order": "ace_low",
                    "bombs_enabled": true,
                    "end_mode": "play_to_last"
                }
            }
        }))
        .await
        .assert_redirect();

    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_c)) as Arc<dyn DeckShuffler>);
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm_rules, seats_rules) = active_match_and_seats(&app, room.id).await?;

    // Active Match Inertia prop exposes all 4 active rules!
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("activeMatch.state", |st: serde_json::Value| {
            st["rules"]["flush_tiebreak"] == "suit_first"
                && st["rules"]["straight_order"] == "ace_low"
                && st["rules"]["bombs_enabled"] == true
                && st["rules"]["end_mode"] == "play_to_last"
        });

    // Seat 0 opens 3C, everyone passes, Seat 0 leads single 2C.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_rules.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm_rules.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm_rules.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_rules.id))
        .acting_as(&players[0])
        .json(card_json(&["2C"]))
        .await
        .assert_redirect();

    // Seat 1 bombs single 2C with Straight Flush (4S-5S-6S-7S-8S)!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_rules.id))
        .acting_as(&players[1])
        .json(card_json(&["4S", "5S", "6S", "7S", "8S"]))
        .await
        .assert_redirect();

    // Seat 2 beats the Straight Flush bomb with a higher Straight Flush of Hearts (10H-JH-QH-KH-AH);
    // under ace_low straights, suited 10-J-Q-K-A is classified as straight_flush so suited 2-3-4-5-6 ranks highest.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm_rules.id))
        .acting_as(&players[2])
        .json(card_json(&["10H", "JH", "QH", "KH", "AH"]))
        .await
        .assert_redirect();

    let (gm_after, _) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(gm_after.current_seat_id, Some(seats_rules[0].id));
    let st: PusoyDosState = serde_json::from_value(gm_after.state).expect("valid state");
    assert_eq!(st.public.trick.unwrap().last_category, "straight_flush");

    // Both 5-card hands were persisted, with the higher straight flush ranked first.
    let hands = app
        .scope(async || {
            PusoyDosHand::query()
                .filter(PusoyDosHand::match_id.eq(gm_rules.id))
                .order_by(PusoyDosHand::rank_score.desc())
                .get()
                .await
        })
        .await?;
    assert_eq!(hands.len(), 2);
    assert_eq!(hands[0].category, "straight_flush");
    assert_eq!(hands[1].category, "straight_flush");
    assert!(hands[0].rank_score > hands[1].rank_score);

    Ok(())
}

#[laravel::test]
async fn play_to_last_transfers_control_clockwise_and_completes_match(app: Application) -> laravel::Result<()> {
    let (room, players) = setup_room_with_players(&app, 3).await?;

    app.patch(format!("/rooms/{}/settings", room.code))
        .acting_as(&players[0])
        .json(json!({
            "selected_game": "pusoy_dos",
            "settings": { "pusoy_dos": { "end_mode": "play_to_last" } }
        }))
        .await
        .assert_redirect();

    // Seed a controlled Play-to-Last match near the end so every HTTP step is fast & crisp.
    let seat0 = [
        "3C", "4C", "5C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "2C",
    ];
    let seat1 = [
        "3S", "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2S",
    ];
    let seat2 = [
        "3H", "4H", "5H", "6H", "7H", "8H", "9H", "10H", "JH", "QH", "KH", "AH", "2H",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (mut gm, seats) = active_match_and_seats(&app, room.id).await?;

    // Trim hands via DB so Seat 0 has 1 card (3C), Seat 1 has 1 card (4S), Seat 2 has 2 cards (5H, 6H).
    app.scope(async || {
        let mut st: PusoyDosState = serde_json::from_value(gm.state.clone()).expect("valid state");
        st.private.hands.insert(seats[0].id, vec![card("3C")]);
        st.private.hands.insert(seats[1].id, vec![card("4S")]);
        st.private.hands.insert(seats[2].id, vec![card("5H"), card("6H")]);
        st.public.seat_card_counts.insert(seats[0].id, 1);
        st.public.seat_card_counts.insert(seats[1].id, 1);
        st.public.seat_card_counts.insert(seats[2].id, 2);
        let state_json = serde_json::to_value(&st).expect("serialize");
        laravel::model::update!(gm { state: state_json }).await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // Seat 0 plays 3C -> exits in 1st place! Match stays active, turn moves to Seat 1.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();

    let (gm_after_exit, _) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(gm_after_exit.status, MatchStatus::Active);
    assert_eq!(gm_after_exit.current_seat_id, Some(seats[1].id));

    // Seat 1 passes, Seat 2 passes -> Control transfers clockwise to Seat 1 (skipping exited Seat 0)!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/pass", room.code, gm.id))
        .acting_as(&players[2])
        .await
        .assert_redirect();

    let (gm_after_transfer, _) = active_match_and_seats(&app, room.id).await?;
    let st_transfer: PusoyDosState = serde_json::from_value(gm_after_transfer.state).expect("valid");
    assert!(st_transfer.public.trick.is_none());
    assert_eq!(st_transfer.public.control_seat_id, Some(seats[1].id));
    assert_eq!(gm_after_transfer.current_seat_id, Some(seats[1].id));

    // Seat 1 plays its last card (4S) -> locks 2nd place, Seat 2 gets 3rd automatically, Match completes!
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[1])
        .json(card_json(&["4S"]))
        .await
        .assert_redirect();

    let completed = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(completed.status, MatchStatus::Completed);
    assert_eq!(completed.winner_player_id, Some(players[0].id));

    let final_seats = app.scope(async || completed.seats_in_order().await).await?;
    assert_eq!(final_seats[0].placement, Some(1));
    assert_eq!(final_seats[0].outcome, Some(SeatOutcome::Win));
    assert_eq!(final_seats[0].cards_remaining, Some(0));
    assert_eq!(final_seats[1].placement, Some(2));
    assert_eq!(final_seats[1].outcome, Some(SeatOutcome::Loss));
    assert_eq!(final_seats[1].cards_remaining, Some(0));
    assert_eq!(final_seats[2].placement, Some(3));
    assert_eq!(final_seats[2].outcome, Some(SeatOutcome::Loss));
    assert_eq!(final_seats[2].cards_remaining, Some(2));

    Ok(())
}

#[laravel::test]
async fn host_cannot_forfeit_or_skip_already_finished_seat_in_play_to_last(app: Application) -> laravel::Result<()> {
    let (room, players) = setup_room_with_players(&app, 3).await?;

    app.patch(format!("/rooms/{}/settings", room.code))
        .acting_as(&players[0])
        .json(json!({
            "selected_game": "pusoy_dos",
            "settings": { "pusoy_dos": { "end_mode": "play_to_last" } }
        }))
        .await
        .assert_redirect();

    let seat0 = [
        "3C", "4C", "5C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC", "AC", "2C",
    ];
    let seat1 = [
        "3S", "4S", "5S", "6S", "7S", "8S", "9S", "10S", "JS", "QS", "KS", "AS", "2S",
    ];
    let seat2 = [
        "3H", "4H", "5H", "6H", "7H", "8H", "9H", "10H", "JH", "QH", "KH", "AH", "2H",
    ];
    let deck = build_deck(&[&seat0, &seat1, &seat2]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (mut gm, seats) = active_match_and_seats(&app, room.id).await?;

    app.scope(async || {
        let mut st: PusoyDosState = serde_json::from_value(gm.state.clone()).expect("valid state");
        st.private.hands.insert(seats[0].id, vec![card("3C")]);
        st.private.hands.insert(seats[1].id, vec![card("4S")]);
        st.private.hands.insert(seats[2].id, vec![card("5H"), card("6H")]);
        st.public.seat_card_counts.insert(seats[0].id, 1);
        st.public.seat_card_counts.insert(seats[1].id, 1);
        st.public.seat_card_counts.insert(seats[2].id, 2);
        let state_json = serde_json::to_value(&st).expect("serialize");
        laravel::model::update!(gm { state: state_json }).await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // Seat 0 finishes 1st.
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[0])
        .json(card_json(&["3C"]))
        .await
        .assert_redirect();

    // Host cannot skip or forfeit Seat 0 now that it has already finished.
    app.post(format!("/rooms/{}/seats/{}/skip", room.code, seats[0].id))
        .acting_as(&players[0])
        .await
        .assert_status(422);
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats[0].id))
        .acting_as(&players[0])
        .await
        .assert_status(422);

    let seat0_after = app
        .scope(async || app::models::Seat::find_or_fail(seats[0].id).await)
        .await?;
    assert_eq!(seat0_after.status, SeatStatus::Active);
    assert_eq!(seat0_after.placement, Some(1));
    assert_eq!(seat0_after.outcome, Some(SeatOutcome::Win));

    // Seat 1 plays 4S to complete the match; Seat 0 remains placement 1 "win".
    app.post(format!("/rooms/{}/matches/{}/pusoy-dos/play", room.code, gm.id))
        .acting_as(&players[1])
        .json(card_json(&["4S"]))
        .await
        .assert_redirect();

    let final_seats = app
        .scope(async || GameMatch::find_or_fail(gm.id).await?.seats_in_order().await)
        .await?;
    assert_eq!(final_seats[0].placement, Some(1));
    assert_eq!(final_seats[0].outcome, Some(SeatOutcome::Win));

    Ok(())
}
