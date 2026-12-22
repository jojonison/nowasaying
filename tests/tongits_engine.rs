use app::games::cards::{Card, standard_deck};
use app::games::tongits::{
    MeldKind, SeatSnapshot, TongitsPhase, TurnPhase, apply_discard, apply_draw_stock, apply_expose_meld, apply_forfeit,
    apply_pickup_discard, apply_sapaw, apply_skip, deadwood_value, deal_tongits, select_tongits_players, validate_meld,
};
use app::models::SeatStatus;

fn c(code: &str) -> Card {
    Card::parse_code(code).unwrap_or_else(|| panic!("invalid card code: {code}"))
}

fn cards(codes: &[&str]) -> Vec<Card> {
    codes.iter().map(|s| c(s)).collect()
}

fn build_tongits_deck(seat_hands: &[&[&str]], stock_top_first: &[&str]) -> Vec<Card> {
    let mut used = std::collections::HashSet::new();
    let mut deck = Vec::with_capacity(52);

    // Round-robin 12 rounds starting from dealer (index 0).
    for i in 0..12 {
        for hand in seat_hands {
            let card = c(hand[i]);
            assert!(used.insert(card), "duplicate card {card}");
            deck.push(card);
        }
    }
    // 13th card goes to dealer (index 0).
    let extra = c(seat_hands[0][12]);
    assert!(used.insert(extra), "duplicate card {extra}");
    deck.push(extra);

    for code in stock_top_first {
        let card = c(code);
        assert!(used.insert(card), "duplicate card {card}");
        deck.push(card);
    }

    for card in standard_deck() {
        if used.insert(card) {
            deck.push(card);
        }
    }
    assert_eq!(deck.len(), 52);
    deck
}

fn make_seats(count: usize) -> Vec<SeatSnapshot> {
    (0..count)
        .map(|i| SeatSnapshot {
            id: (i as u64) + 10,
            player_id: (i as u64) + 100,
            status: SeatStatus::Active,
        })
        .collect()
}

#[test]
fn meld_validation_enforces_sets_and_ace_low_runs() {
    assert_eq!(validate_meld(&cards(&["7C", "7S", "7H"])), Ok(MeldKind::Set));
    assert_eq!(validate_meld(&cards(&["7C", "7S", "7H", "7D"])), Ok(MeldKind::Set));
    assert!(validate_meld(&cards(&["7C", "7C", "7H"])).is_err());
    assert!(validate_meld(&cards(&["7C", "7S"])).is_err());

    // Ace-low runs are valid.
    assert_eq!(validate_meld(&cards(&["AS", "2S", "3S"])), Ok(MeldKind::Run));
    assert_eq!(validate_meld(&cards(&["3H", "AH", "2H", "4H"])), Ok(MeldKind::Run));
    assert_eq!(validate_meld(&cards(&["10D", "JD", "QD", "KD"])), Ok(MeldKind::Run));

    // Ace-high and wrap-around runs are INVALID.
    assert!(validate_meld(&cards(&["QC", "KC", "AC"])).is_err());
    assert!(validate_meld(&cards(&["KC", "AC", "2C"])).is_err());
    // Mixed suit run is INVALID.
    assert!(validate_meld(&cards(&["AS", "2S", "3H"])).is_err());
}

#[test]
fn deadwood_scoring_uses_ace_one_and_face_cards_ten() {
    assert_eq!(deadwood_value(c("AS")), 1);
    assert_eq!(deadwood_value(c("2D")), 2);
    assert_eq!(deadwood_value(c("10H")), 10);
    assert_eq!(deadwood_value(c("JC")), 10);
    assert_eq!(deadwood_value(c("QS")), 10);
    assert_eq!(deadwood_value(c("KD")), 10);
}

#[test]
fn deals_correct_hand_and_stock_sizes_for_two_and_three_players() {
    let seats_2 = make_seats(2);
    let dealt_2 = deal_tongits(&seats_2, seats_2[0].id, standard_deck(), false).expect("2p deal");
    assert_eq!(dealt_2.public.stock_count, 27);
    assert_eq!(dealt_2.private.stock.len(), 27);
    assert_eq!(dealt_2.public.turn_phase, TurnPhase::Play);
    assert_eq!(dealt_2.public.current_seat_id, Some(seats_2[0].id));
    assert_eq!(dealt_2.public.seats[0].hand_count, 13);
    assert_eq!(dealt_2.public.seats[1].hand_count, 12);

    let seats_3 = make_seats(3);
    let dealt_3 = deal_tongits(&seats_3, seats_3[1].id, standard_deck(), true).expect("3p deal");
    assert_eq!(dealt_3.public.stock_count, 15);
    assert_eq!(dealt_3.private.stock.len(), 15);
    assert_eq!(dealt_3.public.dealer_seat_id, seats_3[1].id);
    assert_eq!(dealt_3.public.current_seat_id, Some(seats_3[1].id));
    assert_eq!(dealt_3.public.turn_phase, TurnPhase::Play);
    assert!(dealt_3.public.jackpot_mode);
    assert_eq!(dealt_3.public.seats[0].hand_count, 12);
    assert_eq!(dealt_3.public.seats[1].hand_count, 13);
    assert_eq!(dealt_3.public.seats[2].hand_count, 12);
}

#[test]
fn strict_discard_pickup_requires_new_meld_and_rejects_sapaw_only() {
    let seats = make_seats(2);
    let s0 = [
        "7C", "7S", "7H", "AC", "2C", "3C", "9D", "10D", "JD", "QS", "KS", "8H", "4D",
    ];
    let s1 = ["5C", "6C", "8S", "9S", "10S", "JH", "QH", "KH", "2D", "3D", "6D", "7D"];
    let deck = build_tongits_deck(&[&s0, &s1], &["5D"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    // Seat 0 exposes 7C-7S-7H, then discards 4C? Wait — s0 has 4D.
    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"])).expect("expose set");
    let state = apply_discard(state, seats[0].id, c("4D")).expect("discard 4D");

    assert_eq!(state.public.current_seat_id, Some(seats[1].id));
    assert_eq!(state.public.turn_phase, TurnPhase::Draw);
    assert_eq!(state.public.discard_pile_top, Some(c("4D")));

    // Seat 1 tries to pick up 4D with only 1 card (rejected — must include >= 2 hand cards).
    assert!(apply_pickup_discard(state.clone(), seats[1].id, &cards(&["3D"])).is_err());

    // Seat 1 picks up 4D with 2D + 3D to expose a new Run (2D-3D-4D).
    let state = apply_pickup_discard(state, seats[1].id, &cards(&["2D", "3D"])).expect("pickup meld");
    assert_eq!(state.public.turn_phase, TurnPhase::Play);
    assert_eq!(state.public.discard_pile_top, None);
    assert_eq!(state.public.exposed_melds.len(), 2);
    assert_eq!(state.public.exposed_melds[1].kind, MeldKind::Run);
    assert_eq!(state.public.exposed_melds[1].cards, cards(&["2D", "3D", "4D"]));

    // Seat 1 cannot pick up solely to Sapaw 7D onto seat 0's 7s either.
    let state = apply_discard(state, seats[1].id, c("8S")).expect("s1 discard");
    let state = apply_draw_stock(state, seats[0].id).expect("s0 draw");
    let state = apply_discard(state, seats[0].id, c("8H")).expect("s0 discard 8H");
    assert!(apply_pickup_discard(state, seats[1].id, &cards(&["9S"])).is_err());
}

#[test]
fn sapaw_extends_melds_blocks_opponent_fight_and_clears_after_their_turn() {
    let seats = make_seats(2);
    let s0 = [
        "7C", "7S", "7H", "AS", "2S", "3S", "9C", "10C", "JC", "QC", "KC", "8D", "4H",
    ];
    let s1 = ["7D", "4S", "5S", "8H", "9H", "10H", "JH", "QH", "KH", "2D", "3D", "6D"];
    let deck = build_tongits_deck(&[&s0, &s1], &["5D", "6H"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"])).expect("expose set");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["AS", "2S", "3S"])).expect("expose run");
    let state = apply_discard(state, seats[0].id, c("4H")).expect("s0 discard");

    let set_id = state.public.exposed_melds[0].id.clone();
    let run_id = state.public.exposed_melds[1].id.clone();

    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw");
    assert_eq!(state.public.last_stock_drawer_seat_id, Some(seats[1].id));

    // Sapaw 7D onto seat 0's set AND 4S-5S onto seat 0's run.
    let state = apply_sapaw(state, seats[1].id, &set_id, &cards(&["7D"])).expect("sapaw set");
    let state = apply_sapaw(state, seats[1].id, &run_id, &cards(&["4S", "5S"])).expect("sapaw run");
    assert_eq!(state.public.exposed_melds[0].cards.len(), 4);
    assert_eq!(state.public.exposed_melds[1].cards.len(), 5);
    assert!(state.public.seats[0].fight_blocked);
    assert!(!state.public.seats[1].fight_blocked);

    // Seat 0 finishes their next turn by discarding -> fight_blocked clears!
    let state = apply_discard(state, seats[1].id, c("6D")).expect("s1 discard");
    let state = apply_draw_stock(state, seats[0].id).expect("s0 draw");
    assert!(state.public.seats[0].fight_blocked);
    let state = apply_discard(state, seats[0].id, c("8D")).expect("s0 discard");
    assert!(!state.public.seats[0].fight_blocked);
}

#[test]
fn emptying_hand_by_discard_meld_or_sapaw_triggers_instant_tongits() {
    let seats = make_seats(2);
    // Dealer has 4 sets/runs totaling 12 cards + 1 discard = instant Tongits on turn 1.
    let s0 = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "AS", "2S", "3D", "9D",
    ];
    let s1 = ["6C", "6S", "6H", "7C", "7S", "7H", "8C", "8S", "8H", "10C", "JC", "QC"];
    let deck = build_tongits_deck(&[&s0, &s1], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"])).expect("m1");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"])).expect("m2");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"])).expect("m3");
    let first_meld_id = state.public.exposed_melds[0].id.clone();
    let state = apply_sapaw(state, seats[0].id, &first_meld_id, &cards(&["3D"])).expect("sapaw 3D");
    let state = apply_discard(state, seats[0].id, c("9D")).expect("discard 9D");
    // Still has AS, 2S so not done yet; verify skip/forfeit still work in separate test!
    assert_eq!(state.public.phase, TongitsPhase::Playing);

    // Win by discard when only 1 card remains.
    let s0_win = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let s1_win = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck = build_tongits_deck(&[&s0_win, &s1_win], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal win");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"])).expect("m1");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"])).expect("m2");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"])).expect("m3");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"])).expect("m4");
    let state = apply_discard(state, seats[0].id, c("9D")).expect("final discard");

    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.winner_player_id, Some(seats[0].player_id));
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));
    assert_eq!(state.public.turn_count, 1);
    assert_eq!(state.public.standings[0].outcome, "tongits_win");
    assert_eq!(state.public.standings[0].placement, 1);

    // Win by expose_meld (13 cards: 3 sets of 3 + 1 set of 4).
    let s0_meld_win = [
        "3C", "3S", "3H", "3D", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H",
    ];
    let s1_meld_win = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck = build_tongits_deck(&[&s0_meld_win, &s1_meld_win], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal meld win");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H", "3D"])).expect("m1");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"])).expect("m2");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"])).expect("m3");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"])).expect("m4");
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));

    // Win by sapaw (expose 3+3+3+3, sapaw final 13th card onto first set).
    let deck = build_tongits_deck(&[&s0_meld_win, &s1_meld_win], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal sapaw win");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"])).expect("m1");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"])).expect("m2");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"])).expect("m3");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"])).expect("m4");
    let meld_id = state.public.exposed_melds[0].id.clone();
    let state = apply_sapaw(state, seats[0].id, &meld_id, &cards(&["3D"])).expect("sapaw win");
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));
}

#[test]
fn skip_and_forfeit_advance_turn_and_complete_last_standing() {
    let seats = make_seats(2);
    let state = deal_tongits(&seats, seats[0].id, standard_deck(), false).expect("deal");
    let state = apply_skip(state, seats[0].id);
    assert_eq!(state.public.current_seat_id, Some(seats[1].id));
    assert_eq!(state.public.turn_phase, TurnPhase::Draw);

    let state = apply_forfeit(state, seats[1].id);
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.winner_player_id, Some(seats[0].player_id));
    assert_eq!(state.public.win_method.as_deref(), Some("forfeit"));
}

#[test]
fn selects_winner_as_dealer_and_rotates_waiting_spectators_in() {
    // 4 players: Match 1 seats [1, 2, 3], player 4 waits as Spectator.
    let (m1, d1) = select_tongits_players(&[1, 2, 3, 4], None, None, 3);
    assert_eq!(m1, vec![1, 2, 3]);
    assert_eq!(d1, 0);

    // Player 2 won Match 1 -> Player 2 stays as Dealer AND Player 4 rotates in!
    let (m2, d2) = select_tongits_players(&[1, 2, 3, 4], Some(&m1), Some(2), 3);
    assert_eq!(m2, vec![2, 4, 1]);
    assert_eq!(d2, 0);
    assert!(m2.contains(&4));
    assert!(!m2.contains(&3));

    // 3 players: keeps join order, sets previous winner as dealer index.
    let (m3, d3) = select_tongits_players(&[1, 2, 3], Some(&[1, 2, 3]), Some(3), 3);
    assert_eq!(m3, vec![1, 2, 3]);
    assert_eq!(d3, 2);
}
