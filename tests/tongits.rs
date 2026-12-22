use std::sync::Arc;

use app::events::MatchUpdated;
use app::games::cards::{Card, DeckShuffler, FixedDeckShuffler, standard_deck};
use app::games::tongits::{MeldKind, TongitsPhase, TongitsState, TurnPhase};
use app::models::{
    GameKind, GameMatch, MatchStatus, Player, Room, RoomMembershipRole, Seat, SeatOutcome, SeatStatus,
    TongitsHandResult, TongitsMeld,
};
use laravel::broadcast;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

fn card(code: &str) -> Card {
    Card::parse_code(code).unwrap_or_else(|| panic!("invalid card code: {code}"))
}

fn card_obj(code: &str) -> serde_json::Value {
    let c = card(code);
    json!({ "rank": c.rank, "suit": c.suit })
}

fn cards_array(codes: &[&str]) -> Vec<serde_json::Value> {
    codes.iter().map(|c| card_obj(c)).collect()
}

/// Builds a 52-card Tongits deck dealt round-robin 12 rounds starting from seat 0 (Dealer),
/// then 13th card to Dealer, then `stock_top_first` at the top of the Stock.
fn build_tongits_deck(seat_hands: &[&[&str]], stock_top_first: &[&str]) -> Vec<Card> {
    let mut used = std::collections::HashSet::new();
    let mut deck = Vec::with_capacity(52);

    for i in 0..12 {
        for hand in seat_hands {
            let c = card(hand[i]);
            assert!(used.insert(c), "duplicate card {c} in test deck");
            deck.push(c);
        }
    }
    let extra = card(seat_hands[0][12]);
    assert!(used.insert(extra), "duplicate card {extra} in test deck");
    deck.push(extra);

    for code in stock_top_first {
        let c = card(code);
        assert!(used.insert(c), "duplicate card {c} in test deck");
        deck.push(c);
    }

    for c in standard_deck() {
        if used.insert(c) {
            deck.push(c);
        }
    }
    assert_eq!(deck.len(), 52);
    deck
}

async fn setup_tongits_room(app: &Application, count: usize) -> laravel::Result<(Room, Vec<Player>)> {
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
        .json(json!({ "selected_game": "tongits" }))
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
async fn two_and_three_player_deals_hide_private_hands_and_stock_order(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();

    // --- 2-player deal: 13/12 + 27 Stock ---
    let (room_2p, players_2p) = setup_tongits_room(&app, 2).await?;
    let s0 = [
        "AC", "2C", "3C", "7C", "7S", "7H", "9D", "10D", "JD", "QS", "KS", "8H", "4D",
    ];
    let s1 = ["5C", "6C", "8S", "9S", "10S", "JH", "QH", "KH", "2D", "3D", "6D", "7D"];
    let deck_2p = build_tongits_deck(&[&s0, &s1], &["AD", "2S"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_2p)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room_2p.code))
        .acting_as(&players_2p[0])
        .await
        .assert_redirect();

    let (gm_2p, seats_2p) = active_match_and_seats(&app, room_2p.id).await?;
    assert_eq!(gm_2p.game, GameKind::Tongits);
    assert_eq!(gm_2p.current_seat_id, Some(seats_2p[0].id));
    let st_2p: TongitsState = serde_json::from_value(gm_2p.state.clone()).expect("tongits state");
    assert_eq!(st_2p.public.stock_count, 27);
    assert_eq!(st_2p.public.turn_phase, TurnPhase::Play);
    assert_eq!(st_2p.public.seats[0].hand_count, 13);
    assert_eq!(st_2p.public.seats[1].hand_count, 12);

    // Broadcast payload must never leak private hands or Stock cards.
    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        let s = event.payload.to_string();
        event.payload["match_id"] == gm_2p.id
            && !s.contains("hands")
            && !s.contains("private")
            && !s.contains("stock\"")
    });

    // Opponent (players[1]) sees ONLY their own 12 cards, no stock cards, no dealer hand.
    app.get(format!("/rooms/{}", room_2p.code))
        .acting_as(&players_2p[1])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .equals("activeMatch.game", "tongits")
        .satisfies("activeMatch.myHand", |hand: Vec<Card>| {
            hand.len() == 12 && hand.contains(&card("5C")) && !hand.contains(&card("4D")) && !hand.contains(&card("AD"))
        })
        .satisfies("activeMatch.state", |st: serde_json::Value| {
            st["stockCount"] == 27
                && st.get("stock").is_none()
                && st.get("hands").is_none()
                && st.get("private").is_none()
        });

    // --- 3-player deal: 13/12/12 + 15 Stock ---
    let (room_3p, players_3p) = setup_tongits_room(&app, 3).await?;
    app.swap_as(Arc::new(FixedDeckShuffler::new(standard_deck())) as Arc<dyn DeckShuffler>);
    app.post(format!("/rooms/{}/matches", room_3p.code))
        .acting_as(&players_3p[0])
        .await
        .assert_redirect();

    let (gm_3p, _) = active_match_and_seats(&app, room_3p.id).await?;
    let st_3p: TongitsState = serde_json::from_value(gm_3p.state).expect("tongits state");
    assert_eq!(st_3p.public.stock_count, 15);
    assert_eq!(st_3p.public.seats[0].hand_count, 13);
    assert_eq!(st_3p.public.seats[1].hand_count, 12);
    assert_eq!(st_3p.public.seats[2].hand_count, 12);

    Ok(())
}

#[laravel::test]
async fn strict_discard_pickup_meld_validation_sapaw_and_instant_tongits(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, players) = setup_tongits_room(&app, 2).await?;

    // Seat 0 (Dealer) starts with 13 cards:
    //   Set 7C-7S-7H, Run AC-2C-3C (Ace low!), Set 9C-9S-9H, Set 10C-10S-10H, extra 4D to discard.
    // Seat 1 has 2D-3D so picking up 4D exposes a new Run (2D-3D-4D), plus 7D to Sapaw seat 0's 7s!
    let s0 = [
        "7C", "7S", "7H", "AC", "2C", "3C", "9C", "9S", "9H", "10C", "10S", "10H", "4D",
    ];
    let s1 = ["2D", "3D", "7D", "5H", "6H", "8H", "QH", "KH", "AH", "5S", "6S", "8S"];
    let deck = build_tongits_deck(&[&s0, &s1], &["JD", "QD"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, seats) = active_match_and_seats(&app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    // Wrong seat gets 403.
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_status(403);

    // Dealer exposes Set 7C-7S-7H and Ace-low Run AC-2C-3C.
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["7C", "7S", "7H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["AC", "2C", "3C"]) }))
        .await
        .assert_redirect();

    // Dealer discards 4D -> turn passes to Seat 1 on `draw` phase.
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("4D") }))
        .await
        .assert_redirect();

    // Seat 1 cannot pick up solely to Sapaw (only 1 card sent -> 422!).
    app.post(format!("{base}/pickup-discard"))
        .acting_as(&players[1])
        .json(json!({ "hand_cards": cards_array(&["7D"]) }))
        .await
        .assert_status(422);

    // Seat 1 picks up 4D with 2D+3D -> valid new Run exposed!
    app.post(format!("{base}/pickup-discard"))
        .acting_as(&players[1])
        .json(json!({ "hand_cards": cards_array(&["2D", "3D"]) }))
        .await
        .assert_redirect();

    let (gm_mid, _) = active_match_and_seats(&app, room.id).await?;
    let st_mid: TongitsState = serde_json::from_value(gm_mid.state).expect("state");
    assert_eq!(st_mid.public.exposed_melds.len(), 3);
    assert_eq!(st_mid.public.exposed_melds[2].kind, MeldKind::Run);
    assert_eq!(st_mid.public.discard_pile_top, None);
    let set_7_id = st_mid.public.exposed_melds[0].id.clone();

    // Ensure own_cards never leaks over the wire in exposedMelds.
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[1])
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("activeMatch.state.exposedMelds", |melds: Vec<serde_json::Value>| {
            melds.len() == 3
                && melds
                    .iter()
                    .all(|m| m.get("own_cards").is_none() && m.get("ownCards").is_none())
        });

    // Invalid Q-K-A run is rejected with 422!
    app.post(format!("{base}/meld"))
        .acting_as(&players[1])
        .json(json!({ "cards": cards_array(&["QH", "KH", "AH"]) }))
        .await
        .assert_status(422);

    // Seat 1 Sapaws 7D onto Seat 0's exposed 7s -> sets fight_blocked on Seat 0!
    app.post(format!("{base}/sapaw"))
        .acting_as(&players[1])
        .json(json!({ "meld_id": set_7_id, "cards": cards_array(&["7D"]) }))
        .await
        .assert_redirect();

    let (gm_sapaw, _) = active_match_and_seats(&app, room.id).await?;
    let st_sapaw: TongitsState = serde_json::from_value(gm_sapaw.state).expect("state");
    assert!(st_sapaw.public.seats[0].fight_blocked);
    assert!(!st_sapaw.public.seats[1].fight_blocked);

    // Seat 1 discards 8S -> Seat 0 draws from Stock, exposes 9s & 10s, discards drawn JD -> instant TONGITS win!
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("8S") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["9C", "9S", "9H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["10C", "10S", "10H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("JD") }))
        .await
        .assert_redirect();

    let completed = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(completed.status, MatchStatus::Completed);
    assert_eq!(completed.winner_player_id, Some(players[0].id));
    assert!(completed.ended_at.is_some());

    let done_seats = app.scope(async || completed.seats_in_order().await).await?;
    assert_eq!(done_seats[0].id, seats[0].id);
    assert_eq!(done_seats[0].placement, Some(1));
    assert_eq!(done_seats[0].outcome, Some(SeatOutcome::TongitsWin));
    assert_eq!(done_seats[1].placement, Some(2));
    assert_eq!(done_seats[1].outcome, Some(SeatOutcome::Loss));

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.payload["match_id"] == gm.id && event.payload["status"] == "completed"
    });

    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[1])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .satisfies("lastCompletedMatch", |c: serde_json::Value| {
            c["game"] == "tongits"
                && c["matchId"] == gm.id
                && c["winnerPlayerId"] == players[0].id
                && c["winMethod"] == "tongits"
        });

    Ok(())
}

#[laravel::test]
async fn four_player_room_keeps_spectator_and_rotates_them_in_with_winner_as_dealer(
    app: Application,
) -> laravel::Result<()> {
    let (room, players) = setup_tongits_room(&app, 4).await?;
    app.swap_as(Arc::new(FixedDeckShuffler::new(standard_deck())) as Arc<dyn DeckShuffler>);

    // Match 1: seats players[0..3]; players[3] stays Spectator.
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (m1, seats_m1) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(seats_m1.len(), 3);
    assert_eq!(
        seats_m1.iter().map(|s| s.player_id).collect::<Vec<_>>(),
        vec![players[0].id, players[1].id, players[2].id]
    );

    // Waiting 4th player is Spectator with NO private hand and gets 403 on actions.
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[3])
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("myRole", |r: RoomMembershipRole| r == RoomMembershipRole::Spectator)
        .satisfies("activeMatch.myHand", |h: serde_json::Value| h.is_null());

    app.post(format!("/rooms/{}/matches/{}/tongits/draw-stock", room.code, m1.id))
        .acting_as(&players[3])
        .await
        .assert_status(403);

    // Host skips Seat 0 -> advances to Seat 1, then forfeits Seat 0 and Seat 2 -> players[1] wins Match 1!
    app.post(format!("/rooms/{}/seats/{}/skip", room.code, seats_m1[0].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (m1_after_skip, _) = active_match_and_seats(&app, room.id).await?;
    assert_eq!(m1_after_skip.current_seat_id, Some(seats_m1[1].id));

    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats_m1[0].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats_m1[2].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let m1_done = app.scope(async || GameMatch::find_or_fail(m1.id).await).await?;
    assert_eq!(m1_done.status, MatchStatus::Completed);
    assert_eq!(m1_done.winner_player_id, Some(players[1].id));
    let m1_seats_done = app.scope(async || m1_done.seats_in_order().await).await?;
    assert_eq!(m1_seats_done[0].status, SeatStatus::Forfeited);
    assert_eq!(m1_seats_done[2].status, SeatStatus::Forfeited);

    // Rematch (Match 2): waiting Spectator players[3] rotates into active Seats,
    // AND Match 1 winner players[1] is Dealer!
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (m2, seats_m2) = active_match_and_seats(&app, room.id).await?;
    let m2_player_ids: Vec<u64> = seats_m2.iter().map(|s| s.player_id).collect();
    assert_eq!(m2_player_ids.len(), 3);
    assert!(m2_player_ids.contains(&players[3].id), "spectator should rotate in");
    assert_eq!(m2_player_ids[0], players[1].id, "previous winner should stay as dealer");

    let st_m2: TongitsState = serde_json::from_value(m2.state).expect("m2 state");
    assert_eq!(st_m2.public.dealer_seat_id, seats_m2[0].id);
    assert_eq!(m2.current_seat_id, Some(seats_m2[0].id));
    assert_eq!(st_m2.public.seats[0].hand_count, 13);

    Ok(())
}

#[laravel::test]
async fn fight_sapaw_block_secret_meld_rejection_and_hidden_info(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, players) = setup_tongits_room(&app, 2).await?;

    let s0 = [
        "7C", "7S", "7H", "AC", "2C", "3C", "9D", "10D", "JD", "QS", "KS", "8H", "4D",
    ];
    let s1 = ["5S", "6S", "7D", "8S", "9S", "10S", "JH", "QH", "KH", "2D", "3D", "6D"];
    let deck = build_tongits_deck(&[&s0, &s1], &["5D", "6H", "9C"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm, _) = active_match_and_seats(&app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    // Seat 0 discards without exposing any Meld (keeps Secret Meld AC-2C-3C + 7s).
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("4D") }))
        .await
        .assert_redirect();

    // Seat 1 has only Secret Melds (0 exposed Melds) -> Fight rejected (422).
    app.post(format!("{base}/fight"))
        .acting_as(&players[1])
        .json(json!({}))
        .await
        .assert_status(422);

    // Seat 1 draws and discards.
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("6D") }))
        .await
        .assert_redirect();

    // Seat 0 exposes 7s and discards 8H; Seat 1 Sapaws 7D onto Seat 0's 7s and discards 3D.
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["7C", "7S", "7H"]) }))
        .await
        .assert_redirect();
    let (gm_meld, _) = active_match_and_seats(&app, room.id).await?;
    let st_meld: TongitsState = serde_json::from_value(gm_meld.state).expect("state");
    let set_id = st_meld.public.exposed_melds[0].id.clone();

    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("8H") }))
        .await
        .assert_redirect();

    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/sapaw"))
        .acting_as(&players[1])
        .json(json!({ "meld_id": set_id, "cards": cards_array(&["7D"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("3D") }))
        .await
        .assert_redirect();

    // Seat 0 was Sapaw-ed -> calling Fight is rejected (422).
    app.post(format!("{base}/fight"))
        .acting_as(&players[0])
        .json(json!({}))
        .await
        .assert_status(422);

    // Seat 0 completes their turn to clear fight_blocked, Seat 1 exposes a run and discards,
    // then Seat 0 calls Fight cleanly!
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("QS") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("2D") }))
        .await
        .assert_redirect();

    app.post(format!("{base}/fight"))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (gm_fight, _) = active_match_and_seats(&app, room.id).await?;
    let st_fight: TongitsState = serde_json::from_value(gm_fight.state).expect("fight state");
    assert_eq!(st_fight.public.phase, TongitsPhase::Fighting);

    // During Fighting phase, opponent hands and Stock order must NOT leak to clients or broadcasts.
    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[1])
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("activeMatch.state", |st: serde_json::Value| {
            st["phase"] == "fighting"
                && st.get("hands").is_none()
                && st.get("stock").is_none()
                && st["standings"].as_array().is_some_and(|a| a.is_empty())
        })
        .satisfies("activeMatch.myHand", |hand: Vec<Card>| {
            !hand.contains(&card("AC")) && !hand.contains(&card("9D"))
        });

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|ev| {
        let s = ev.payload.to_string();
        ev.payload["reason"] == "fight" && !s.contains("hands") && !s.contains("private")
    });

    // Caller cannot respond to their own Fight (403).
    app.post(format!("{base}/fight-response"))
        .acting_as(&players[0])
        .json(json!({ "decision": "fold" }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn fight_all_fold_and_challenge_tie_persist_stats(app: Application) -> laravel::Result<()> {
    // --- Branch A: All opponents fold -> caller wins immediately ---
    let (room_fold, players_fold) = setup_tongits_room(&app, 2).await?;
    let s0 = [
        "7C", "7S", "7H", "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "2D",
    ];
    let s1 = [
        "6C", "6S", "6H", "8C", "8S", "8H", "9C", "9S", "9H", "10C", "10S", "10H",
    ];
    let deck = build_tongits_deck(&[&s0, &s1], &["2S", "2H"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room_fold.code))
        .acting_as(&players_fold[0])
        .await
        .assert_redirect();
    let (gm_fold, _) = active_match_and_seats(&app, room_fold.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room_fold.code, gm_fold.id);

    app.post(format!("{base}/meld"))
        .acting_as(&players_fold[0])
        .json(json!({ "cards": cards_array(&["7C", "7S", "7H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players_fold[0])
        .json(json!({ "card": card_obj("2D") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players_fold[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players_fold[1])
        .json(json!({ "card": card_obj("2S") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/fight"))
        .acting_as(&players_fold[0])
        .await
        .assert_redirect();
    app.post(format!("{base}/fight-response"))
        .acting_as(&players_fold[1])
        .json(json!({ "decision": "fold" }))
        .await
        .assert_redirect();

    let done_fold = app.scope(async || GameMatch::find_or_fail(gm_fold.id).await).await?;
    assert_eq!(done_fold.status, MatchStatus::Completed);
    assert_eq!(done_fold.winner_player_id, Some(players_fold[0].id));
    let fold_state: TongitsState = serde_json::from_value(done_fold.state).expect("state");
    assert_eq!(fold_state.public.win_method.as_deref(), Some("fight"));
    assert_eq!(fold_state.public.win_reason.as_deref(), Some("fight_fold"));
    for entry in &fold_state.public.standings {
        assert!(!entry.revealed);
        assert_eq!(entry.deadwood, 0);
        assert!(entry.secret_melds.is_empty());
        assert!(entry.deadwood_cards.is_empty());
    }

    let (results, melds) = app
        .scope(async || {
            let r = TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm_fold.id))
                .get()
                .await?;
            let m = TongitsMeld::query()
                .filter(TongitsMeld::match_id.eq(gm_fold.id))
                .get()
                .await?;
            Ok::<_, laravel::Error>((r, m))
        })
        .await?;
    assert_eq!(results.len(), 2);
    let win_row = results.iter().find(|r| r.player_id == players_fold[0].id).unwrap();
    assert!(win_row.is_winner);
    assert_eq!(win_row.win_method.as_deref(), Some("fight"));
    assert_eq!(win_row.deadwood, 0);
    assert_eq!(melds.len(), 1);
    assert_eq!(melds[0].kind, "set");
    assert_eq!(melds[0].size, 3);

    // --- Branch B: 3-player Challenge tie -> Challenger beats Caller, folded stays hidden ---
    let (room_ch, players_ch) = setup_tongits_room(&app, 3).await?;
    let s2 = ["JC", "JS", "JH", "QC", "QS", "QH", "KC", "KS", "KH", "AD", "3D", "4D"];
    let deck_ch = build_tongits_deck(&[&s0, &s1, &s2], &["2S", "2H", "5D"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_ch)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room_ch.code))
        .acting_as(&players_ch[0])
        .await
        .assert_redirect();
    let (gm_ch, _) = active_match_and_seats(&app, room_ch.id).await?;
    let base_ch = format!("/rooms/{}/matches/{}/tongits", room_ch.code, gm_ch.id);

    app.post(format!("{base_ch}/meld"))
        .acting_as(&players_ch[0])
        .json(json!({ "cards": cards_array(&["7C", "7S", "7H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/discard"))
        .acting_as(&players_ch[0])
        .json(json!({ "card": card_obj("2D") }))
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/draw-stock"))
        .acting_as(&players_ch[1])
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/discard"))
        .acting_as(&players_ch[1])
        .json(json!({ "card": card_obj("2S") }))
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/draw-stock"))
        .acting_as(&players_ch[2])
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/discard"))
        .acting_as(&players_ch[2])
        .json(json!({ "card": card_obj("2H") }))
        .await
        .assert_redirect();

    app.post(format!("{base_ch}/fight"))
        .acting_as(&players_ch[0])
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/fight-response"))
        .acting_as(&players_ch[1])
        .json(json!({ "decision": "challenge" }))
        .await
        .assert_redirect();
    app.post(format!("{base_ch}/fight-response"))
        .acting_as(&players_ch[2])
        .json(json!({ "decision": "fold" }))
        .await
        .assert_redirect();

    let done_ch = app.scope(async || GameMatch::find_or_fail(gm_ch.id).await).await?;
    assert_eq!(done_ch.status, MatchStatus::Completed);
    // Challenger (players_ch[1]) beats Caller (players_ch[0]) on 0-0 tie!
    assert_eq!(done_ch.winner_player_id, Some(players_ch[1].id));

    let ch_state: TongitsState = serde_json::from_value(done_ch.state).expect("state");
    assert_eq!(ch_state.public.win_method.as_deref(), Some("fight"));
    assert_eq!(ch_state.public.win_reason.as_deref(), Some("fight_showdown"));
    let folded_entry = ch_state
        .public
        .standings
        .iter()
        .find(|s| s.player_id == players_ch[2].id)
        .unwrap();
    assert!(!folded_entry.revealed);
    assert!(folded_entry.secret_melds.is_empty());
    assert!(folded_entry.deadwood_cards.is_empty());

    Ok(())
}

#[laravel::test]
async fn stock_out_burned_auto_loses_and_all_burned_tie_goes_to_last_drawer(app: Application) -> laravel::Result<()> {
    // --- Case 1: 0 exposed Melds (even with 0 deadwood Secret Melds) is Burned and auto-loses ---
    let (room, players) = setup_tongits_room(&app, 2).await?;
    let s0 = [
        "7C", "7S", "7H", "9D", "10D", "JD", "QS", "KS", "8H", "4D", "2C", "3C", "5D",
    ];
    let s1 = ["AC", "AD", "AH", "3S", "4S", "5S", "6C", "6D", "6H", "8C", "8D", "8S"];
    let deck = build_tongits_deck(&[&s0, &s1], &["KH"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm, _) = active_match_and_seats(&app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    // Trim Stock to 1 final card (KH) so the next draw triggers Stock-out.
    app.scope(async || {
        let mut m = GameMatch::find_or_fail(gm.id).await?;
        let mut st: TongitsState = serde_json::from_value(m.state.clone()).expect("state");
        st.private.stock = vec![card("KH")];
        st.public.stock_count = 1;
        let state_json = serde_json::to_value(&st).expect("serialize");
        update!(m { state: state_json }).await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["7C", "7S", "7H"]) }))
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("5D") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("KH") }))
        .await
        .assert_redirect();

    let done = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(done.status, MatchStatus::Completed);
    assert_eq!(done.winner_player_id, Some(players[0].id));

    let st_done: TongitsState = serde_json::from_value(done.state).expect("done state");
    assert_eq!(st_done.public.win_method.as_deref(), Some("stock_out"));
    let p1_standing = st_done
        .public
        .standings
        .iter()
        .find(|s| s.player_id == players[1].id)
        .unwrap();
    assert!(p1_standing.is_burned);
    assert_eq!(p1_standing.deadwood, 0);
    assert_eq!(p1_standing.outcome, SeatOutcome::Burned);

    let db_results = app
        .scope(async || {
            TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm.id))
                .get()
                .await
        })
        .await?;
    let p1_res = db_results.iter().find(|r| r.player_id == players[1].id).unwrap();
    assert!(p1_res.is_burned);
    assert_eq!(p1_res.deadwood, 0);
    assert!(!p1_res.is_winner);

    // --- Case 2: All Burned tie -> last Stock drawer wins ---
    let (room_t, players_t) = setup_tongits_room(&app, 2).await?;
    let s0_t = [
        "AC", "AD", "AH", "3S", "4S", "5S", "6C", "6D", "6H", "8C", "8D", "8S", "9D",
    ];
    let s1_t = ["2C", "2D", "2H", "4C", "4D", "4H", "7C", "7D", "7H", "9C", "9S", "9H"];
    let deck_t = build_tongits_deck(&[&s0_t, &s1_t], &["10D"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_t)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room_t.code))
        .acting_as(&players_t[0])
        .await
        .assert_redirect();
    let (gm_t, _) = active_match_and_seats(&app, room_t.id).await?;
    let base_t = format!("/rooms/{}/matches/{}/tongits", room_t.code, gm_t.id);

    app.scope(async || {
        let mut m = GameMatch::find_or_fail(gm_t.id).await?;
        let mut st: TongitsState = serde_json::from_value(m.state.clone()).expect("state");
        st.private.stock = vec![card("10D")];
        st.public.stock_count = 1;
        let state_json = serde_json::to_value(&st).expect("serialize");
        update!(m { state: state_json }).await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.post(format!("{base_t}/discard"))
        .acting_as(&players_t[0])
        .json(json!({ "card": card_obj("9D") }))
        .await
        .assert_redirect();
    app.post(format!("{base_t}/draw-stock"))
        .acting_as(&players_t[1])
        .await
        .assert_redirect();
    app.post(format!("{base_t}/discard"))
        .acting_as(&players_t[1])
        .json(json!({ "card": card_obj("10D") }))
        .await
        .assert_redirect();

    let done_t = app.scope(async || GameMatch::find_or_fail(gm_t.id).await).await?;
    assert_eq!(done_t.status, MatchStatus::Completed);
    assert_eq!(done_t.winner_player_id, Some(players_t[1].id));

    Ok(())
}

#[laravel::test]
async fn jackpot_mode_tracks_streak_resets_on_opponent_win_and_completes_on_two_in_a_row(
    app: Application,
) -> laravel::Result<()> {
    let (room, players) = setup_tongits_room(&app, 2).await?;
    app.patch(format!("/rooms/{}/settings", room.code))
        .acting_as(&players[0])
        .json(json!({
            "selected_game": "tongits",
            "settings": { "tongits": { "jackpot_mode": true } }
        }))
        .await
        .assert_redirect();

    let win_hand = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let lose_hand = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck_p0_wins = build_tongits_deck(&[&win_hand, &lose_hand], &["KD"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_p0_wins.clone())) as Arc<dyn DeckShuffler>);

    // Launch Hand 1 (Dealer = players[0]).
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm, _) = active_match_and_seats(&app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    // Hand 1: players[0] wins Tongits -> HandOver, streak_count == 1, Match still Active!
    for meld in [
        &["3C", "3S", "3H"][..],
        &["4C", "4S", "4H"][..],
        &["5C", "5S", "5H"][..],
        &["6C", "6S", "6H"][..],
    ] {
        app.post(format!("{base}/meld"))
            .acting_as(&players[0])
            .json(json!({ "cards": cards_array(meld) }))
            .await
            .assert_redirect();
    }
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("9D") }))
        .await
        .assert_redirect();

    let (gm_h1, _) = active_match_and_seats(&app, room.id).await?;
    let st_h1: TongitsState = serde_json::from_value(gm_h1.state).expect("h1 state");
    assert_eq!(st_h1.public.phase, TongitsPhase::HandOver);
    assert_eq!(st_h1.public.hand_number, 1);
    assert_eq!(st_h1.public.streak_player_id, Some(players[0].id));
    assert_eq!(st_h1.public.streak_count, 1);

    // Deal Hand 2: give players[1] a winning hand via draw-stock + melds? Even simpler:
    // Give players[0] lose_hand (13 cards) and players[1] win_hand's 12 cards + drawn 9D!
    let p0_lose_13 = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC", "AD",
    ];
    let p1_win_12 = ["3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H"];
    let deck_p1_wins = build_tongits_deck(&[&p0_lose_13, &p1_win_12], &["9D"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_p1_wins)) as Arc<dyn DeckShuffler>);

    app.post(format!("{base}/next-hand"))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("AD") }))
        .await
        .assert_redirect();
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    for meld in [
        &["3C", "3S", "3H"][..],
        &["4C", "4S", "4H"][..],
        &["5C", "5S", "5H"][..],
        &["6C", "6S", "6H"][..],
    ] {
        app.post(format!("{base}/meld"))
            .acting_as(&players[1])
            .json(json!({ "cards": cards_array(meld) }))
            .await
            .assert_redirect();
    }
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("9D") }))
        .await
        .assert_redirect();

    // Streak reset to players[1] with count == 1! Match still active!
    let (gm_h2, _) = active_match_and_seats(&app, room.id).await?;
    let st_h2: TongitsState = serde_json::from_value(gm_h2.state).expect("h2 state");
    assert_eq!(st_h2.public.phase, TongitsPhase::HandOver);
    assert_eq!(st_h2.public.hand_number, 2);
    assert_eq!(st_h2.public.streak_player_id, Some(players[1].id));
    assert_eq!(st_h2.public.streak_count, 1);

    // Deal Hand 3: Dealer is now previous hand winner (players[1])!
    // Give players[1] (index 0 in deck since Dealer is dealt first!) win_hand!
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck_p0_wins)) as Arc<dyn DeckShuffler>);
    app.post(format!("{base}/next-hand"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    let (gm_h3, seats_h3) = active_match_and_seats(&app, room.id).await?;
    let st_h3: TongitsState = serde_json::from_value(gm_h3.state).expect("h3 state");
    assert_eq!(st_h3.public.dealer_seat_id, seats_h3[1].id);
    assert_eq!(st_h3.public.hand_number, 3);

    for meld in [
        &["3C", "3S", "3H"][..],
        &["4C", "4S", "4H"][..],
        &["5C", "5S", "5H"][..],
        &["6C", "6S", "6H"][..],
    ] {
        app.post(format!("{base}/meld"))
            .acting_as(&players[1])
            .json(json!({ "cards": cards_array(meld) }))
            .await
            .assert_redirect();
    }
    app.post(format!("{base}/discard"))
        .acting_as(&players[1])
        .json(json!({ "card": card_obj("9D") }))
        .await
        .assert_redirect();

    // 2 consecutive wins by players[1] -> Match COMPLETED!
    let done = app.scope(async || GameMatch::find_or_fail(gm.id).await).await?;
    assert_eq!(done.status, MatchStatus::Completed);
    assert_eq!(done.winner_player_id, Some(players[1].id));
    let st_done: TongitsState = serde_json::from_value(done.state).expect("done state");
    assert_eq!(st_done.public.streak_count, 2);
    assert_eq!(st_done.public.hand_history.len(), 3);

    // 3 hands x 2 players = 6 TongitsHandResult rows; 4 melds per hand x 3 = 12 TongitsMeld rows!
    let (results, melds) = app
        .scope(async || {
            let r = TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm.id))
                .get()
                .await?;
            let m = TongitsMeld::query()
                .filter(TongitsMeld::match_id.eq(gm.id))
                .get()
                .await?;
            Ok::<_, laravel::Error>((r, m))
        })
        .await?;
    assert_eq!(results.len(), 6);
    assert_eq!(melds.len(), 12);

    Ok(())
}

#[laravel::test]
async fn forfeit_win_hides_deadwood_and_aborted_match_does_not_affect_rotation(
    app: Application,
) -> laravel::Result<()> {
    let (room, players) = setup_tongits_room(&app, 4).await?;

    // Match 1 completes with players[0..3] seated; players[0] wins by forfeit.
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm1, seats1) = active_match_and_seats(&app, room.id).await?;
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats1[1].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats1[2].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let done1 = app.scope(async || GameMatch::find_or_fail(gm1.id).await).await?;
    assert_eq!(done1.status, MatchStatus::Completed);
    let st1: TongitsState = serde_json::from_value(done1.state).expect("done1 state");
    for entry in &st1.public.standings {
        assert!(!entry.revealed);
        assert_eq!(entry.deadwood, 0);
        assert!(entry.secret_melds.is_empty());
        assert!(entry.deadwood_cards.is_empty());
    }

    // Match 2 rotates players[3] in (alongside winner players[0] and players[1]), then is aborted.
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm2, seats2) = active_match_and_seats(&app, room.id).await?;
    let seated2: Vec<u64> = seats2.iter().map(|s| s.player_id).collect();
    assert!(seated2.contains(&players[0].id));
    assert!(seated2.contains(&players[3].id));
    app.post(format!("/rooms/{}/matches/{}/abort", room.code, gm2.id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    // Match 3 must still rotate relative to completed Match 1, NOT aborted Match 2.
    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (_gm3, seats3) = active_match_and_seats(&app, room.id).await?;
    let seated3: Vec<u64> = seats3.iter().map(|s| s.player_id).collect();
    assert_eq!(seated3, seated2);

    Ok(())
}

async fn setup_two_player_jackpot_hand_over(
    app: &Application,
) -> laravel::Result<(Room, Vec<Player>, GameMatch, Vec<Seat>)> {
    let (room, players) = setup_tongits_room(app, 2).await?;
    app.patch(format!("/rooms/{}/settings", room.code))
        .acting_as(&players[0])
        .json(json!({
            "selected_game": "tongits",
            "settings": { "tongits": { "jackpot_mode": true } }
        }))
        .await
        .assert_redirect();

    let win_hand = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let lose_hand = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck = build_tongits_deck(&[&win_hand, &lose_hand], &["KD"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm, seats) = active_match_and_seats(app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    for meld in [
        &["3C", "3S", "3H"][..],
        &["4C", "4S", "4H"][..],
        &["5C", "5S", "5H"][..],
        &["6C", "6S", "6H"][..],
    ] {
        app.post(format!("{base}/meld"))
            .acting_as(&players[0])
            .json(json!({ "cards": cards_array(meld) }))
            .await
            .assert_redirect();
    }
    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("9D") }))
        .await
        .assert_redirect();

    let (gm_after, _) = active_match_and_seats(app, room.id).await?;
    let st: TongitsState = serde_json::from_value(gm_after.state.clone()).expect("hand_over state");
    assert_eq!(st.public.phase, TongitsPhase::HandOver);
    Ok((room, players, gm_after, seats))
}

#[laravel::test]
async fn host_skip_during_hand_over_does_not_duplicate_tongits_stats_records(app: Application) -> laravel::Result<()> {
    let (room, players, gm, seats) = setup_two_player_jackpot_hand_over(&app).await?;
    let (before_results, before_melds) = app
        .scope(async || {
            let r = TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm.id))
                .get()
                .await?;
            let m = TongitsMeld::query()
                .filter(TongitsMeld::match_id.eq(gm.id))
                .get()
                .await?;
            Ok::<_, laravel::Error>((r.len(), m.len()))
        })
        .await?;
    assert_eq!(before_results, 2);
    assert_eq!(before_melds, 4);

    app.post(format!("/rooms/{}/seats/{}/skip", room.code, seats[1].id))
        .acting_as(&players[0])
        .await
        .assert_status(422);

    let (after_results, after_melds) = app
        .scope(async || {
            let r = TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm.id))
                .get()
                .await?;
            let m = TongitsMeld::query()
                .filter(TongitsMeld::match_id.eq(gm.id))
                .get()
                .await?;
            Ok::<_, laravel::Error>((r.len(), m.len()))
        })
        .await?;
    assert_eq!(after_results, before_results);
    assert_eq!(after_melds, before_melds);

    Ok(())
}

#[laravel::test]
async fn opponent_sapaw_does_not_credit_four_of_a_kind_to_original_meld_owner_in_stats(
    app: Application,
) -> laravel::Result<()> {
    let (room, players) = setup_tongits_room(&app, 2).await?;

    let s0 = [
        "3C", "3S", "3H", "4C", "5C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC",
    ];
    let s1 = ["3D", "4D", "5D", "6D", "7D", "8D", "9D", "10D", "JD", "QD", "KD", "AD"];
    let deck = build_tongits_deck(&[&s0, &s1], &["2D"]);
    app.swap_as(Arc::new(FixedDeckShuffler::new(deck)) as Arc<dyn DeckShuffler>);

    app.post(format!("/rooms/{}/matches", room.code))
        .acting_as(&players[0])
        .await
        .assert_redirect();
    let (gm, seats) = active_match_and_seats(&app, room.id).await?;
    let base = format!("/rooms/{}/matches/{}/tongits", room.code, gm.id);

    // P0 exposes 3-of-a-kind 3s and discards KC.
    app.post(format!("{base}/meld"))
        .acting_as(&players[0])
        .json(json!({ "cards": cards_array(&["3C", "3S", "3H"]) }))
        .await
        .assert_redirect();
    let (gm_mid, _) = active_match_and_seats(&app, room.id).await?;
    let st_mid: TongitsState = serde_json::from_value(gm_mid.state).expect("mid state");
    let meld_id = st_mid.public.exposed_melds[0].id.clone();

    app.post(format!("{base}/discard"))
        .acting_as(&players[0])
        .json(json!({ "card": card_obj("KC") }))
        .await
        .assert_redirect();

    // P1 draws and Sapaws 3D onto P0's 3-of-a-kind, making it 4 cards on the table.
    app.post(format!("{base}/draw-stock"))
        .acting_as(&players[1])
        .await
        .assert_redirect();
    app.post(format!("{base}/sapaw"))
        .acting_as(&players[1])
        .json(json!({ "meld_id": meld_id, "cards": cards_array(&["3D"]) }))
        .await
        .assert_redirect();

    // Finish hand by forfeiting P1.
    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats[1].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let melds = app
        .scope(async || TongitsMeld::query().filter(TongitsMeld::match_id.eq(gm.id)).get().await)
        .await?;
    assert_eq!(melds.len(), 1);
    assert_eq!(melds[0].size, 3);
    assert_eq!(melds[0].player_id, players[0].id);

    app.get("/stats?tab=tongits")
        .acting_as(&players[0])
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("tongits.bestSets", 0);

    Ok(())
}

#[laravel::test]
async fn host_forfeit_during_hand_over_completes_two_player_jackpot_without_duplicating_stats_or_deadlocking(
    app: Application,
) -> laravel::Result<()> {
    let (room, players, gm, seats) = setup_two_player_jackpot_hand_over(&app).await?;

    app.post(format!("/rooms/{}/seats/{}/forfeit", room.code, seats[1].id))
        .acting_as(&players[0])
        .await
        .assert_redirect();

    let (done, results, melds) = app
        .scope(async || {
            let done = GameMatch::find_or_fail(gm.id).await?;
            let r = TongitsHandResult::query()
                .filter(TongitsHandResult::match_id.eq(gm.id))
                .get()
                .await?;
            let m = TongitsMeld::query()
                .filter(TongitsMeld::match_id.eq(gm.id))
                .get()
                .await?;
            Ok::<_, laravel::Error>((done, r, m))
        })
        .await?;
    assert_eq!(done.status, MatchStatus::Completed);
    assert_eq!(done.winner_player_id, Some(players[0].id));
    assert_eq!(results.len(), 2);
    assert_eq!(melds.len(), 4);

    Ok(())
}
