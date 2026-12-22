use std::sync::Arc;

use app::events::MatchUpdated;
use app::games::cards::{Card, DeckShuffler, FixedDeckShuffler, standard_deck};
use app::games::tongits::{MeldKind, TongitsState, TurnPhase};
use app::models::{GameKind, GameMatch, MatchStatus, Player, Room, RoomMembershipRole, Seat, SeatStatus};
use laravel::broadcast;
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
        .satisfies("myTongitsHand", |hand: Vec<Card>| {
            hand.len() == 12 && hand.contains(&card("5C")) && !hand.contains(&card("4D")) && !hand.contains(&card("AD"))
        })
        .satisfies("tongitsState", |st: serde_json::Value| {
            st["stock_count"] == 27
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
        .json(json!({ "handCards": cards_array(&["7D"]) }))
        .await
        .assert_status(422);

    // Seat 1 picks up 4D with 2D+3D -> valid new Run exposed!
    app.post(format!("{base}/pickup-discard"))
        .acting_as(&players[1])
        .json(json!({ "handCards": cards_array(&["2D", "3D"]) }))
        .await
        .assert_redirect();

    let (gm_mid, _) = active_match_and_seats(&app, room.id).await?;
    let st_mid: TongitsState = serde_json::from_value(gm_mid.state).expect("state");
    assert_eq!(st_mid.public.exposed_melds.len(), 3);
    assert_eq!(st_mid.public.exposed_melds[2].kind, MeldKind::Run);
    assert_eq!(st_mid.public.discard_pile_top, None);
    let set_7_id = st_mid.public.exposed_melds[0].id.clone();

    // Invalid Q-K-A run is rejected with 422!
    app.post(format!("{base}/meld"))
        .acting_as(&players[1])
        .json(json!({ "cards": cards_array(&["QH", "KH", "AH"]) }))
        .await
        .assert_status(422);

    // Seat 1 Sapaws 7D onto Seat 0's exposed 7s -> sets fight_blocked on Seat 0!
    app.post(format!("{base}/sapaw"))
        .acting_as(&players[1])
        .json(json!({ "meldId": set_7_id, "cards": cards_array(&["7D"]) }))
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
    assert_eq!(done_seats[0].outcome.as_deref(), Some("tongits_win"));
    assert_eq!(done_seats[1].placement, Some(2));
    assert_eq!(done_seats[1].outcome.as_deref(), Some("loss"));

    broadcasts.assert_broadcasted_where::<MatchUpdated>(|event| {
        event.payload["match_id"] == gm.id && event.payload["status"] == "completed"
    });

    app.get(format!("/rooms/{}", room.code))
        .acting_as(&players[1])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rooms/Show")
        .satisfies("lastCompletedTongits", |c: serde_json::Value| {
            c["matchId"] == gm.id && c["winnerPlayerId"] == players[0].id && c["winMethod"] == "tongits"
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
        .satisfies("myTongitsHand", |h: serde_json::Value| h.is_null());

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
