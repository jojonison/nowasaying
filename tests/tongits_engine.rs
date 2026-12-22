use app::games::cards::{Card, standard_deck};
use app::games::tongits::{
    FightResponse, MeldKind, SeatSnapshot, TongitsError, TongitsPhase, TurnPhase, apply_call_fight, apply_discard,
    apply_draw_stock, apply_expose_meld, apply_fight_response, apply_forfeit, apply_pickup_discard, apply_sapaw,
    apply_skip, deadwood_value, deal_next_hand, deal_tongits, evaluate_secret_melds, select_tongits_players,
    validate_meld,
};
use app::models::{SeatOutcome, SeatStatus};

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
    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"]))
        .expect("expose set")
        .state;
    let state = apply_discard(state, seats[0].id, c("4D")).expect("discard 4D").state;

    assert_eq!(state.public.current_seat_id, Some(seats[1].id));
    assert_eq!(state.public.turn_phase, TurnPhase::Draw);
    assert_eq!(state.public.discard_pile_top, Some(c("4D")));

    // Seat 1 tries to pick up 4D with only 1 card (rejected — must include >= 2 hand cards).
    assert!(apply_pickup_discard(state.clone(), seats[1].id, &cards(&["3D"])).is_err());

    // Seat 1 picks up 4D with 2D + 3D to expose a new Run (2D-3D-4D).
    let state = apply_pickup_discard(state, seats[1].id, &cards(&["2D", "3D"]))
        .expect("pickup meld")
        .state;
    assert_eq!(state.public.turn_phase, TurnPhase::Play);
    assert_eq!(state.public.discard_pile_top, None);
    assert_eq!(state.public.exposed_melds.len(), 2);
    assert_eq!(state.public.exposed_melds[1].kind, MeldKind::Run);
    assert_eq!(state.public.exposed_melds[1].cards, cards(&["2D", "3D", "4D"]));

    // Seat 1 cannot pick up solely to Sapaw 7D onto seat 0's 7s either.
    let state = apply_discard(state, seats[1].id, c("8S")).expect("s1 discard").state;
    let state = apply_draw_stock(state, seats[0].id).expect("s0 draw").state;
    let state = apply_discard(state, seats[0].id, c("8H")).expect("s0 discard 8H").state;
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

    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"]))
        .expect("expose set")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["AS", "2S", "3S"]))
        .expect("expose run")
        .state;
    let state = apply_discard(state, seats[0].id, c("4H")).expect("s0 discard").state;

    let set_id = state.public.exposed_melds[0].id.clone();
    let run_id = state.public.exposed_melds[1].id.clone();

    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw").state;
    assert_eq!(state.public.last_stock_drawer_seat_id, Some(seats[1].id));

    // Sapaw 7D onto seat 0's set AND 4S-5S onto seat 0's run.
    let state = apply_sapaw(state, seats[1].id, &set_id, &cards(&["7D"]))
        .expect("sapaw set")
        .state;
    let state = apply_sapaw(state, seats[1].id, &run_id, &cards(&["4S", "5S"]))
        .expect("sapaw run")
        .state;
    assert_eq!(state.public.exposed_melds[0].cards.len(), 4);
    assert_eq!(state.public.exposed_melds[1].cards.len(), 5);
    assert!(state.public.seats[0].fight_blocked);
    assert!(!state.public.seats[1].fight_blocked);

    // Seat 0 finishes their next turn by discarding -> fight_blocked clears!
    let state = apply_discard(state, seats[1].id, c("6D")).expect("s1 discard").state;
    let state = apply_draw_stock(state, seats[0].id).expect("s0 draw").state;
    assert!(state.public.seats[0].fight_blocked);
    let state = apply_discard(state, seats[0].id, c("8D")).expect("s0 discard").state;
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

    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .expect("m1")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .expect("m2")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .expect("m3")
        .state;
    let first_meld_id = state.public.exposed_melds[0].id.clone();
    let state = apply_sapaw(state, seats[0].id, &first_meld_id, &cards(&["3D"]))
        .expect("sapaw 3D")
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).expect("discard 9D").state;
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
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .expect("m1")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .expect("m2")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .expect("m3")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .expect("m4")
        .state;
    let win_tx = apply_discard(state, seats[0].id, c("9D")).expect("final discard");
    assert!(win_tx.completed_hand.is_some());
    let state = win_tx.state;

    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.winner_player_id, Some(seats[0].player_id));
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));
    assert_eq!(state.public.turn_count, 1);
    assert_eq!(state.public.standings[0].outcome, SeatOutcome::TongitsWin);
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
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H", "3D"]))
        .expect("m1")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .expect("m2")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .expect("m3")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .expect("m4")
        .state;
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));

    // Win by sapaw (expose 3+3+3+3, sapaw final 13th card onto first set).
    let deck = build_tongits_deck(&[&s0_meld_win, &s1_meld_win], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal sapaw win");
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .expect("m1")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .expect("m2")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .expect("m3")
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .expect("m4")
        .state;
    let meld_id = state.public.exposed_melds[0].id.clone();
    let state = apply_sapaw(state, seats[0].id, &meld_id, &cards(&["3D"]))
        .expect("sapaw win")
        .state;
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.win_method.as_deref(), Some("tongits"));
}

#[test]
fn skip_and_forfeit_advance_turn_and_complete_last_standing() {
    let seats = make_seats(2);
    let state = deal_tongits(&seats, seats[0].id, standard_deck(), false).expect("deal");
    let state = apply_skip(state, seats[0].id).state;
    assert_eq!(state.public.current_seat_id, Some(seats[1].id));
    assert_eq!(state.public.turn_phase, TurnPhase::Draw);

    let state = apply_forfeit(state, seats[1].id).state;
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

#[test]
fn optimal_secret_meld_solver_splits_four_card_run_to_free_card_for_set() {
    // Run 4H-5H-6H-7H overlaps Set 7H-7S-7C.
    // Greedy taking 4H-5H-6H-7H leaves 7S+7C = 14 deadwood.
    // Optimal splits off 7H: Run 4H-5H-6H + Set 7H-7S-7C = 0 deadwood!
    let eval = evaluate_secret_melds(&cards(&["4H", "5H", "6H", "7H", "7S", "7C"]));
    assert_eq!(eval.deadwood, 0);
    assert!(eval.deadwood_cards.is_empty());
    assert_eq!(eval.secret_melds.len(), 2);
}

#[test]
fn optimal_secret_meld_solver_splits_four_card_set_to_free_card_for_run() {
    // Set 9C-9D-9H-9S overlaps Run 9S-10S-JS.
    // Greedy taking 9C-9D-9H-9S leaves 10S+JS = 20 deadwood.
    // Optimal splits off 9S: Set 9C-9D-9H + Run 9S-10S-JS = 0 deadwood!
    let eval = evaluate_secret_melds(&cards(&["9C", "9D", "9H", "9S", "10S", "JS"]));
    assert_eq!(eval.deadwood, 0);
    assert!(eval.deadwood_cards.is_empty());
    assert_eq!(eval.secret_melds.len(), 2);
}

#[test]
fn optimal_secret_meld_solver_minimizes_deadwood_across_competing_overlaps() {
    // 7H-8H-9H-10H-JH overlaps with 10C-10D-10H (and extra KD = 10 deadwood).
    // Taking Run 7H-8H-9H + Set 10C-10D-10H leaves JH + KD = 20.
    // Taking Run 7H-8H-9H-10H-JH leaves 10C + 10D + KD = 30.
    // Taking Run 7H-8H-9H-10H leaves 10C + 10D + JH + KD = 40.
    let eval = evaluate_secret_melds(&cards(&["7H", "8H", "9H", "10H", "JH", "10C", "10D", "KD"]));
    assert_eq!(eval.deadwood, 20);
    assert_eq!(eval.deadwood_cards.len(), 2);
    assert!(eval.deadwood_cards.contains(&c("JH")));
    assert!(eval.deadwood_cards.contains(&c("KD")));
    assert_eq!(eval.secret_melds.len(), 2);

    // 13-card complex competing hand:
    // Run 3D-4D-5D-6D (3+4+5+6=18) vs Set 3C-3S-3D (9) & Run 4D-5D-6D (15) -> 3+3+3 + 4+5+6 = 24
    // Set 6C-6S-6H-6D + 7D-8D -> splitting 6D for 6D-7D-8D saves 15 vs leaving 15, AND 6C-6S-6H still saves 18!
    // Leftover AC (1) + KH (10) = 11 total deadwood!
    let eval_13 = evaluate_secret_melds(&cards(&[
        "3C", "3S", "3D", "4D", "5D", "6C", "6S", "6H", "6D", "7D", "8D", "AC", "KH",
    ]));
    assert_eq!(eval_13.deadwood, 11);
    assert_eq!(eval_13.secret_melds.len(), 3);
    assert_eq!(eval_13.deadwood_cards, cards(&["AC", "KH"]));
}

#[test]
fn optimal_secret_meld_solver_enforces_ace_low_only_and_handles_empty_or_unmelded() {
    // A-2-3 is a valid Secret Meld (0 deadwood).
    let ace_low = evaluate_secret_melds(&cards(&["AS", "2S", "3S"]));
    assert_eq!(ace_low.deadwood, 0);
    assert_eq!(ace_low.secret_melds.len(), 1);
    assert_eq!(ace_low.secret_melds[0].kind, MeldKind::Run);

    // Q-K-A is NOT valid (deadwood = 10 + 10 + 1 = 21).
    let ace_high = evaluate_secret_melds(&cards(&["QS", "KS", "AS"]));
    assert_eq!(ace_high.deadwood, 21);
    assert!(ace_high.secret_melds.is_empty());
    assert_eq!(ace_high.deadwood_cards.len(), 3);

    // Empty hand.
    let empty = evaluate_secret_melds(&[]);
    assert_eq!(empty.deadwood, 0);
    assert!(empty.secret_melds.is_empty());
    assert!(empty.deadwood_cards.is_empty());

    // Competing Ace-low run vs Ace-set: AS-2S-3S vs AS-AC-AD.
    // Taking AS-2S-3S (6) leaves AC+AD = 2 deadwood.
    // Taking AS-AC-AD (3) leaves 2S+3S = 5 deadwood.
    // Optimal MUST pick the Run AS-2S-3S!
    let ace_choice = evaluate_secret_melds(&cards(&["AS", "2S", "3S", "AC", "AD"]));
    assert_eq!(ace_choice.deadwood, 2);
    assert_eq!(ace_choice.deadwood_cards, cards(&["AC", "AD"]));
    assert_eq!(ace_choice.secret_melds[0].kind, MeldKind::Run);

    // Zero-deadwood full 12-card hidden hand (4 secret melds).
    let hidden_zero = evaluate_secret_melds(&cards(&[
        "AC", "2C", "3C", "4S", "4H", "4D", "7C", "7S", "7H", "JD", "QD", "KD",
    ]));
    assert_eq!(hidden_zero.deadwood, 0);
    assert!(hidden_zero.deadwood_cards.is_empty());
    assert_eq!(hidden_zero.secret_melds.len(), 4);
}

#[test]
fn fight_requires_exposed_meld_unblocked_and_draw_phase() {
    let seats = make_seats(2);
    // Seat 0 has a Secret Meld (AC-2C-3C) plus another set (7C-7S-7H), Seat 1 has a Secret Meld (5S-6S-7S) only.
    let s0 = [
        "7C", "7S", "7H", "AC", "2C", "3C", "9D", "10D", "JD", "QS", "KS", "8H", "4D",
    ];
    let s1 = ["5S", "6S", "7D", "8S", "9S", "10S", "JH", "QH", "KH", "2D", "3D", "6D"];
    let deck = build_tongits_deck(&[&s0, &s1], &["5D", "6H", "9C"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    // On play phase, Fight is rejected.
    assert_eq!(
        apply_call_fight(state.clone(), seats[0].id),
        Err(TongitsError::AlreadyDrew)
    );

    // Seat 0 discards without exposing any meld, Seat 1 draws and discards.
    let state = apply_discard(state, seats[0].id, c("4D")).expect("s0 discard").state;
    // Seat 1 has 0 exposed melds (even with Secret Melds!) -> Fight rejected.
    assert_eq!(
        apply_call_fight(state.clone(), seats[1].id),
        Err(TongitsError::FightRequiresExposedMeld)
    );

    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw").state;
    let state = apply_discard(state, seats[1].id, c("6D")).expect("s1 discard").state;
    // Seat 0 also has 0 exposed melds (Secret Melds don't qualify!).
    assert_eq!(
        apply_call_fight(state.clone(), seats[0].id),
        Err(TongitsError::FightRequiresExposedMeld)
    );

    // Now test Sapaw blocking Fight.
    let state = apply_draw_stock(state, seats[0].id).expect("s0 draw").state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"]))
        .expect("s0 expose")
        .state;
    let set_id = state.public.exposed_melds[0].id.clone();
    let state = apply_discard(state, seats[0].id, c("8H")).expect("s0 discard").state;

    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw").state;
    let state = apply_sapaw(state, seats[1].id, &set_id, &cards(&["7D"]))
        .expect("s1 sapaw 7D")
        .state;
    let state = apply_discard(state, seats[1].id, c("3D")).expect("s1 discard").state;

    // Seat 0 was Sapaw-ed since their last turn -> Fight blocked!
    assert_eq!(
        apply_call_fight(state.clone(), seats[0].id),
        Err(TongitsError::FightBlockedBySapaw)
    );
}

#[test]
fn fight_all_fold_wins_immediately_and_challenge_tie_favors_challenger() {
    let seats = make_seats(3);
    // All 3 players have 10 deadwood if exposed, or easy secret melds:
    // Seat 0 exposes 7C-7S-7H, keeps 3 sets + 2D (dw=2) after discard 4D.
    // Seat 1 keeps 3 sets + 2S (dw=2) -> ties caller!
    // Seat 2 will fold in challenge test.
    let s0 = [
        "7C", "7S", "7H", "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "2D",
    ];
    let s1 = [
        "6C", "6S", "6H", "8C", "8S", "8H", "9C", "9S", "9H", "10C", "10S", "10H",
    ];
    let s2 = ["JC", "JS", "JH", "QC", "QS", "QH", "KC", "KS", "KH", "AD", "3D", "4D"];
    let deck = build_tongits_deck(&[&s0, &s1, &s2], &["2S", "2H", "5D", "6D"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    // Seat 0 exposes 7s, discards 2D -> remaining hand is 9 cards = 3 secret sets = 0 deadwood!
    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"]))
        .expect("s0 meld")
        .state;
    let state = apply_discard(state, seats[0].id, c("2D")).expect("s0 discard").state;
    // Seat 1 draws 2S, discards 2S -> remaining 12 cards = 4 secret sets = 0 deadwood!
    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw").state;
    let state = apply_discard(state, seats[1].id, c("2S")).expect("s1 discard").state;
    // Seat 2 draws 2H, discards 2H -> remaining 12 cards.
    let state = apply_draw_stock(state, seats[2].id).expect("s2 draw").state;
    let state = apply_discard(state, seats[2].id, c("2H")).expect("s2 discard").state;

    // Seat 0 calls Fight!
    let fight_state = apply_call_fight(state, seats[0].id).expect("call fight").state;
    assert_eq!(fight_state.public.phase, TongitsPhase::Fighting);
    assert!(fight_state.public.standings.is_empty());

    // Branch A: both fold -> caller wins immediately (`win_method == "fight"`, `win_reason == "fight_fold"`).
    let f1 = apply_fight_response(fight_state.clone(), seats[1].id, FightResponse::Fold)
        .expect("s1 fold")
        .state;
    assert_eq!(f1.public.phase, TongitsPhase::Fighting);
    let f2 = apply_fight_response(f1, seats[2].id, FightResponse::Fold)
        .expect("s2 fold")
        .state;
    assert_eq!(f2.public.phase, TongitsPhase::Completed);
    assert_eq!(f2.public.winner_seat_id, Some(seats[0].id));
    assert_eq!(f2.public.win_method.as_deref(), Some("fight"));
    assert_eq!(f2.public.win_reason.as_deref(), Some("fight_fold"));
    assert!(f2.public.standings.iter().all(|s| !s.revealed));

    // Branch B: Seat 1 challenges (0 dw vs caller's 0 dw), Seat 2 folds -> Challenger (Seat 1) beats Caller!
    let c1 = apply_fight_response(fight_state, seats[1].id, FightResponse::Challenge)
        .expect("s1 challenge")
        .state;
    assert_eq!(c1.public.phase, TongitsPhase::Fighting);
    let c2 = apply_fight_response(c1, seats[2].id, FightResponse::Fold)
        .expect("s2 fold")
        .state;
    assert_eq!(c2.public.phase, TongitsPhase::Completed);
    assert_eq!(c2.public.winner_seat_id, Some(seats[1].id));
    assert_eq!(c2.public.win_method.as_deref(), Some("fight"));
    assert_eq!(c2.public.win_reason.as_deref(), Some("fight_showdown"));

    let s0_entry = c2.public.standings.iter().find(|s| s.seat_id == seats[0].id).unwrap();
    let s1_entry = c2.public.standings.iter().find(|s| s.seat_id == seats[1].id).unwrap();
    let s2_entry = c2.public.standings.iter().find(|s| s.seat_id == seats[2].id).unwrap();
    assert!(s0_entry.revealed && s0_entry.deadwood == 0 && s0_entry.secret_melds.len() == 3);
    assert!(s1_entry.revealed && s1_entry.deadwood == 0 && s1_entry.secret_melds.len() == 4);
    assert!(!s2_entry.revealed && s2_entry.secret_melds.is_empty() && s2_entry.deadwood_cards.is_empty());
}

#[test]
fn stock_out_burned_auto_loses_even_with_zero_deadwood_and_tie_goes_to_last_stock_drawer() {
    let seats = make_seats(2);
    // Seat 0 exposes 7C-7S-7H, keeps high deadwood (9D+10D+JD+QS+KS = 50).
    // Seat 1 keeps 4 FULL Secret Melds = 0 Deadwood, 0 exposed Melds -> BURNED!
    let s0 = [
        "7C", "7S", "7H", "9D", "10D", "JD", "QS", "KS", "8H", "4D", "2C", "3C", "5D",
    ];
    let s1 = ["AC", "AD", "AH", "3S", "4S", "5S", "6C", "6D", "6H", "8C", "8D", "8S"];
    let deck = build_tongits_deck(&[&s0, &s1], &["KH"]);
    let mut state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");
    // Simulate only 1 card left in Stock to test stock-out cleanly.
    state.private.stock = vec![c("KH")];
    state.public.stock_count = 1;

    let state = apply_expose_meld(state, seats[0].id, &cards(&["7C", "7S", "7H"]))
        .expect("s0 meld")
        .state;
    let state = apply_discard(state, seats[0].id, c("5D")).expect("s0 discard").state;
    // Seat 1 draws final Stock card (KH), discards KH -> forced Stock-out showdown!
    let state = apply_draw_stock(state, seats[1].id).expect("s1 draw final").state;
    assert_eq!(state.public.stock_count, 0);
    assert_eq!(state.public.last_stock_drawer_seat_id, Some(seats[1].id));

    let done = apply_discard(state, seats[1].id, c("KH"))
        .expect("s1 discard triggers stock out")
        .state;
    assert_eq!(done.public.phase, TongitsPhase::Completed);
    assert_eq!(done.public.win_method.as_deref(), Some("stock_out"));
    assert_eq!(done.public.winner_seat_id, Some(seats[0].id));
    let s1_entry = done.public.standings.iter().find(|s| s.seat_id == seats[1].id).unwrap();
    assert!(s1_entry.is_burned);
    assert_eq!(s1_entry.deadwood, 0);
    assert_eq!(s1_entry.outcome, SeatOutcome::Burned);
    assert!(s1_entry.revealed);

    // Case 2: Both Burned -> lowest deadwood wins, and on tie last_stock_drawer_seat_id wins!
    let s0_tie = [
        "AC", "AD", "AH", "3S", "4S", "5S", "6C", "6D", "6H", "8C", "8D", "8S", "9D",
    ];
    let s1_tie = ["2C", "2D", "2H", "4C", "4D", "4H", "7C", "7D", "7H", "9C", "9S", "9H"];
    let deck_tie = build_tongits_deck(&[&s0_tie, &s1_tie], &["10D"]);
    let mut state_tie = deal_tongits(&seats, seats[0].id, deck_tie, false).expect("deal tie");
    state_tie.private.stock = vec![c("10D")];
    state_tie.public.stock_count = 1;

    let state_tie = apply_discard(state_tie, seats[0].id, c("9D"))
        .expect("s0 discard")
        .state;
    let state_tie = apply_draw_stock(state_tie, seats[1].id).expect("s1 draw final").state;
    let done_tie = apply_discard(state_tie, seats[1].id, c("10D"))
        .expect("stock out tie")
        .state;
    assert_eq!(done_tie.public.phase, TongitsPhase::Completed);
    assert_eq!(done_tie.public.win_method.as_deref(), Some("stock_out"));
    assert_eq!(done_tie.public.winner_seat_id, Some(seats[1].id));
    assert!(done_tie.public.standings.iter().all(|s| s.is_burned));
}

#[test]
fn jackpot_mode_requires_two_consecutive_hand_wins_to_complete_match() {
    let seats = make_seats(2);
    let win_s0 = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let lose_s1 = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck1 = build_tongits_deck(&[&win_s0, &lose_s1], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck1, true).expect("deal jackpot h1");
    assert_eq!(state.public.hand_number, 1);
    assert_eq!(state.public.streak_count, 0);

    // Hand 1: Seat 0 wins Tongits -> HandOver, streak_count == 1, NOT Completed!
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .unwrap()
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).unwrap().state;
    assert_eq!(state.public.phase, TongitsPhase::HandOver);
    assert_eq!(state.public.streak_player_id, Some(seats[0].player_id));
    assert_eq!(state.public.streak_count, 1);
    assert_eq!(state.public.hand_history.len(), 1);

    // Deal Hand 2: Seat 0 is Dealer again. Give Seat 1 winning hand? No, give Seat 0 a 2nd win after Seat 1 first breaks streak!
    let deck2 = build_tongits_deck(&[&win_s0, &lose_s1], &["KD"]);
    let state = deal_next_hand(state, deck2).expect("deal hand 2").state;
    assert_eq!(state.public.phase, TongitsPhase::Playing);
    assert_eq!(state.public.hand_number, 2);
    assert_eq!(state.public.dealer_seat_id, seats[0].id);
    assert_eq!(state.public.streak_count, 1);

    // Hand 2: Seat 0 wins a 2nd consecutive hand -> Match Completed!
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .unwrap()
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).unwrap().state;
    assert_eq!(state.public.phase, TongitsPhase::Completed);
    assert_eq!(state.public.streak_count, 2);
    assert_eq!(state.public.winner_player_id, Some(seats[0].player_id));
    assert_eq!(state.public.hand_history.len(), 2);
}

#[test]
fn deal_next_hand_skips_forfeited_seats_and_adjusts_stock_count() {
    let seats = make_seats(3);
    let s0 = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let s1 = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let s2 = ["AC", "AS", "AH", "2C", "2S", "2H", "3D", "4D", "5D", "6D", "7D", "8D"];
    let deck1 = build_tongits_deck(&[&s0, &s1, &s2], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck1, true).expect("deal 3-player jackpot");

    // Seat 2 forfeits during Hand 1 (leaving 2 active seats).
    let state = apply_forfeit(state, seats[2].id).state;
    assert_eq!(state.public.phase, TongitsPhase::Playing);

    // Seat 0 wins Tongits -> HandOver.
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .unwrap()
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).unwrap().state;
    assert_eq!(state.public.phase, TongitsPhase::HandOver);

    // Deal Hand 2: only the 2 active seats receive cards (13 + 12 + 27 Stock = 52).
    let next = deal_next_hand(state, standard_deck()).expect("deal next hand").state;
    assert_eq!(next.public.seats.len(), 2);
    assert_eq!(next.private.hands.len(), 2);
    assert!(!next.private.hands.contains_key(&seats[2].id));
    assert_eq!(next.private.hands[&seats[0].id].len(), 13);
    assert_eq!(next.private.hands[&seats[1].id].len(), 12);
    assert_eq!(next.public.stock_count, 27);
    assert_eq!(next.private.stock.len(), 27);
}

#[test]
fn unrevealed_standings_hide_deadwood_on_forfeit_win() {
    let seats = make_seats(2);
    let s0 = [
        "KC", "KS", "KH", "QC", "QS", "10C", "10S", "9C", "9S", "8C", "8S", "7C", "7S",
    ];
    let s1 = ["JC", "JS", "JH", "AD", "2D", "3D", "4D", "5D", "6D", "7D", "8D", "9D"];
    let deck = build_tongits_deck(&[&s0, &s1], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");
    let done = apply_forfeit(state, seats[1].id).state;
    assert_eq!(done.public.phase, TongitsPhase::Completed);
    assert_eq!(done.public.win_method.as_deref(), Some("forfeit"));
    for entry in &done.public.standings {
        assert!(!entry.revealed);
        assert_eq!(entry.deadwood, 0);
        assert!(entry.secret_melds.is_empty());
        assert!(entry.deadwood_cards.is_empty());
    }
}

#[test]
fn forfeit_during_hand_over_completes_two_player_jackpot_match_without_duplicating_hand_history() {
    let seats = make_seats(2);
    let s0 = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let s1 = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let deck = build_tongits_deck(&[&s0, &s1], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, true).expect("deal 2-player jackpot");

    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .unwrap()
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).unwrap().state;
    assert_eq!(state.public.phase, TongitsPhase::HandOver);
    assert_eq!(state.public.hand_history.len(), 1);

    let done_tx = apply_forfeit(state, seats[1].id);
    assert!(done_tx.completed_hand.is_none());
    let done = done_tx.state;
    assert_eq!(done.public.phase, TongitsPhase::Completed);
    assert_eq!(done.public.winner_seat_id, Some(seats[0].id));
    assert_eq!(done.public.winner_player_id, Some(seats[0].player_id));
    assert_eq!(done.public.hand_history.len(), 1);
    assert_eq!(done.public.standings.len(), 2);
    assert_eq!(done.public.standings[0].seat_id, seats[0].id);
    assert_eq!(done.public.standings[0].placement, 1);
    assert_eq!(done.public.standings[0].outcome, SeatOutcome::Win);
    assert_eq!(done.public.standings[1].seat_id, seats[1].id);
    assert_eq!(done.public.standings[1].placement, 2);
    assert_eq!(done.public.standings[1].outcome, SeatOutcome::Forfeited);
}

#[test]
fn forfeit_during_hand_over_in_three_player_jackpot_excludes_forfeited_seat_from_next_hand() {
    let seats = make_seats(3);
    let s0 = [
        "3C", "3S", "3H", "4C", "4S", "4H", "5C", "5S", "5H", "6C", "6S", "6H", "9D",
    ];
    let s1 = [
        "7C", "7S", "7H", "8C", "8S", "8H", "10C", "10S", "10H", "JC", "QC", "KC",
    ];
    let s2 = ["AC", "AS", "AH", "2C", "2S", "2H", "3D", "4D", "5D", "6D", "7D", "8D"];
    let deck = build_tongits_deck(&[&s0, &s1, &s2], &["KD"]);
    let state = deal_tongits(&seats, seats[0].id, deck, true).expect("deal 3-player jackpot");

    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["4C", "4S", "4H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["5C", "5S", "5H"]))
        .unwrap()
        .state;
    let state = apply_expose_meld(state, seats[0].id, &cards(&["6C", "6S", "6H"]))
        .unwrap()
        .state;
    let state = apply_discard(state, seats[0].id, c("9D")).unwrap().state;
    assert_eq!(state.public.phase, TongitsPhase::HandOver);

    let after_forfeit = apply_forfeit(state, seats[2].id).state;
    assert_eq!(after_forfeit.public.phase, TongitsPhase::HandOver);
    assert_eq!(
        after_forfeit
            .public
            .seats
            .iter()
            .find(|s| s.seat_id == seats[2].id)
            .unwrap()
            .status,
        SeatStatus::Forfeited
    );

    let next = deal_next_hand(after_forfeit, standard_deck())
        .expect("deal next hand")
        .state;
    assert_eq!(next.public.seats.len(), 2);
    assert_eq!(next.private.hands.len(), 2);
    assert!(!next.private.hands.contains_key(&seats[2].id));
}

#[test]
fn opponent_sapaw_extends_table_meld_without_changing_owner_cards() {
    let seats = make_seats(2);
    let s0 = [
        "3C", "3S", "3H", "4C", "5C", "6C", "7C", "8C", "9C", "10C", "JC", "QC", "KC",
    ];
    let s1 = ["3D", "4D", "5D", "6D", "7D", "8D", "9D", "10D", "JD", "QD", "KD", "AD"];
    let deck = build_tongits_deck(&[&s0, &s1], &["2D"]);
    let state = deal_tongits(&seats, seats[0].id, deck, false).expect("deal");

    // Seat 0 exposes 3-of-a-kind 3s and discards KC.
    let state = apply_expose_meld(state, seats[0].id, &cards(&["3C", "3S", "3H"]))
        .unwrap()
        .state;
    let meld_id = state.public.exposed_melds[0].id.clone();
    let state = apply_discard(state, seats[0].id, c("KC")).unwrap().state;

    // Seat 1 draws and Sapaws 3D onto Seat 0's meld.
    let state = apply_draw_stock(state, seats[1].id).unwrap().state;
    let state = apply_sapaw(state, seats[1].id, &meld_id, &cards(&["3D"]))
        .unwrap()
        .state;

    let meld = &state.public.exposed_melds[0];
    assert_eq!(meld.cards.len(), 4);
    assert_eq!(state.meld_owner_cards(&meld_id).len(), 3);
    assert!(!state.meld_owner_cards(&meld_id).contains(&c("3D")));

    let public_json = serde_json::to_value(&state.public).expect("public json");
    assert!(!public_json.to_string().contains("own_cards"));
    assert!(!public_json.to_string().contains("ownCards"));

    // Self-Sapaw onto own meld DOES grow owner_cards.
    let state = apply_expose_meld(state, seats[1].id, &cards(&["4D", "5D", "6D"]))
        .unwrap()
        .state;
    let s1_meld_id = state.public.exposed_melds[1].id.clone();
    let state = apply_sapaw(state, seats[1].id, &s1_meld_id, &cards(&["7D"]))
        .unwrap()
        .state;
    assert_eq!(state.public.exposed_melds[1].cards.len(), 4);
    assert_eq!(state.meld_owner_cards(&s1_meld_id).len(), 4);
}
