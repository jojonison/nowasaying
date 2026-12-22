use app::games::cards::{Card, DeckShuffler, FixedDeckShuffler, Rank, Suit, standard_deck};
use app::games::pusoy_dos::{
    EndMode, FiveCardCategory, FlushTiebreak, PlayError, PusoyDosRules, SeatSnapshot, StraightOrder, apply_forfeit,
    apply_pass, apply_play, apply_skip, can_beat, classify_combo, deal_game, pusoy_rank_cmp,
};
use app::models::{SeatOutcome, SeatStatus};

fn cards(codes: &[&str]) -> Vec<Card> {
    codes
        .iter()
        .map(|code| Card::parse_code(code).unwrap_or_else(|| panic!("invalid card code: {code}")))
        .collect()
}

fn default_rules() -> PusoyDosRules {
    PusoyDosRules {
        flush_tiebreak: FlushTiebreak::RankFirst,
        straight_order: StraightOrder::AceHigh,
        bombs_enabled: false,
        end_mode: EndMode::FirstOut,
    }
}

#[test]
fn standard_deck_has_52_unique_cards_and_fixed_shuffler_preserves_order() {
    let mut deck = standard_deck();
    assert_eq!(deck.len(), 52);

    let mut seen = std::collections::HashSet::new();
    for card in &deck {
        assert!(seen.insert(*card), "duplicate card {card}");
    }

    let custom = cards(&["2D", "AS", "3C", "10H"]);
    let shuffler = FixedDeckShuffler::new(custom.clone());
    shuffler.shuffle(&mut deck);
    assert_eq!(deck, custom);
}

#[test]
fn classic_filipino_rank_and_suit_ordering() {
    let order = [
        "3C", "3S", "3H", "3D", "4C", "10C", "JC", "QC", "KC", "AC", "2C", "2S", "2H", "2D",
    ];
    let parsed = cards(&order);
    for pair in parsed.windows(2) {
        assert!(
            pusoy_rank_cmp(pair[0], pair[1]).is_lt(),
            "expected {} < {}",
            pair[0],
            pair[1]
        );
    }
    assert_eq!(Card::new(Rank::Ten, Suit::Hearts).to_string(), "10H");
    assert_eq!(Card::parse_code("2d"), Some(Card::new(Rank::Two, Suit::Diamonds)));
}

#[test]
fn dealing_counts_match_spec_for_2_through_10_players() {
    let rules = default_rules();
    let expected = [
        (2, 13, 26),
        (3, 13, 13),
        (4, 13, 0),
        (5, 10, 2),
        (6, 8, 4),
        (7, 7, 3),
        (8, 6, 4),
        (9, 5, 7),
        (10, 5, 2),
    ];

    for (player_count, per_seat, excluded_count) in expected {
        let seat_ids: Vec<u64> = (100..100 + player_count as u64).collect();
        let deal = deal_game(&seat_ids, standard_deck(), &rules).expect("deal succeeds");
        assert_eq!(
            deal.public.excluded_cards.len(),
            excluded_count,
            "excluded count for {player_count} players"
        );
        for seat_id in &seat_ids {
            assert_eq!(
                deal.private.hands[seat_id].len(),
                per_seat,
                "hand size for {player_count} players"
            );
            assert_eq!(deal.public.seat_card_counts[seat_id], per_seat);
        }
        assert!(deal.public.current_seat_id.is_some());
        assert_eq!(deal.public.current_seat_id, deal.public.control_seat_id);
        let starter = deal.public.current_seat_id.unwrap();
        let opening_card = deal.public.opening_card;
        assert!(deal.private.hands[&starter].contains(&opening_card));
        assert!(!deal.public.excluded_cards.contains(&opening_card));
        assert_eq!(deal.public.must_include_card, Some(opening_card));
    }
}

#[test]
fn excluded_three_of_clubs_gives_control_to_next_lowest_dealt_card() {
    let rules = default_rules();
    let mut deck = standard_deck();
    let three_clubs = Card::parse_code("3C").unwrap();
    let three_spades = Card::parse_code("3S").unwrap();
    let three_hearts = Card::parse_code("3H").unwrap();

    // Put 3C and 3S at the very end so they become excluded for 3 players (13 excluded).
    deck.retain(|c| *c != three_clubs && *c != three_spades && *c != three_hearts);
    // Put 3H at index 1 (second seat's first card).
    deck.insert(1, three_hearts);
    deck.push(three_clubs);
    deck.push(three_spades);

    let deal = deal_game(&[10, 20, 30], deck, &rules).expect("deal succeeds");
    assert!(deal.public.excluded_cards.contains(&three_clubs));
    assert!(deal.public.excluded_cards.contains(&three_spades));
    assert_eq!(deal.public.opening_card, three_hearts);
    assert_eq!(deal.public.current_seat_id, Some(20));
    assert_eq!(deal.public.must_include_card, Some(three_hearts));
}

#[test]
fn classifies_and_compares_singles_pairs_and_triples() {
    let rules = default_rules();

    let c3c = classify_combo(&cards(&["3C"]), &rules).unwrap();
    let c2d = classify_combo(&cards(&["2D"]), &rules).unwrap();
    assert!(can_beat(&c2d, &c3c, &rules));
    assert!(!can_beat(&c3c, &c2d, &rules));

    let p5cs = classify_combo(&cards(&["5C", "5S"]), &rules).unwrap();
    let p5hd = classify_combo(&cards(&["5H", "5D"]), &rules).unwrap();
    assert!(can_beat(&p5hd, &p5cs, &rules));
    assert!(!can_beat(&p5cs, &p5hd, &rules));

    let t7 = classify_combo(&cards(&["7C", "7S", "7H"]), &rules).unwrap();
    let ta = classify_combo(&cards(&["AC", "AS", "AD"]), &rules).unwrap();
    assert!(can_beat(&ta, &t7, &rules));
    assert!(!can_beat(&p5hd, &c2d, &rules));
    assert!(!can_beat(&t7, &p5hd, &rules));

    // Invalid mismatched sets
    assert!(classify_combo(&cards(&["3C", "4C"]), &rules).is_err());
    assert!(classify_combo(&cards(&["3C", "3S", "4H"]), &rules).is_err());
    assert!(classify_combo(&cards(&["3C", "3S", "3H", "3D"]), &rules).is_err());
}

#[test]
fn classifies_and_ranks_all_five_card_categories() {
    let rules = default_rules();

    let straight_wheel = classify_combo(&cards(&["AC", "2D", "3H", "4S", "5C"]), &rules).unwrap();
    let straight_two_low = classify_combo(&cards(&["2C", "3D", "4H", "5S", "6C"]), &rules).unwrap();
    let straight_broadway = classify_combo(&cards(&["10C", "JD", "QH", "KS", "AC"]), &rules).unwrap();
    let flush_low = classify_combo(&cards(&["3D", "5D", "7D", "9D", "QD"]), &rules).unwrap();
    let flush_high = classify_combo(&cards(&["3C", "5C", "7C", "9C", "KC"]), &rules).unwrap();
    let flush_tie_suit = classify_combo(&cards(&["3S", "5S", "7S", "9S", "KS"]), &rules).unwrap();
    let full_house_low = classify_combo(&cards(&["4C", "4S", "4H", "AD", "AS"]), &rules).unwrap();
    let full_house_high = classify_combo(&cards(&["5C", "5S", "5H", "3D", "3S"]), &rules).unwrap();
    let quads_low = classify_combo(&cards(&["6C", "6S", "6H", "6D", "2C"]), &rules).unwrap();
    let quads_high = classify_combo(&cards(&["8C", "8S", "8H", "8D", "3C"]), &rules).unwrap();
    let straight_flush_low = classify_combo(&cards(&["3C", "4C", "5C", "6C", "7C"]), &rules).unwrap();
    let straight_flush_high = classify_combo(&cards(&["9H", "10H", "JH", "QH", "KH"]), &rules).unwrap();
    let royal_clubs = classify_combo(&cards(&["10C", "JC", "QC", "KC", "AC"]), &rules).unwrap();
    let royal_diamonds = classify_combo(&cards(&["10D", "JD", "QD", "KD", "AD"]), &rules).unwrap();

    assert_eq!(straight_wheel.five_card_category(), Some(FiveCardCategory::Straight));
    assert_eq!(flush_low.five_card_category(), Some(FiveCardCategory::Flush));
    assert_eq!(full_house_low.five_card_category(), Some(FiveCardCategory::FullHouse));
    assert_eq!(quads_low.five_card_category(), Some(FiveCardCategory::FourOfAKind));
    assert_eq!(
        straight_flush_low.five_card_category(),
        Some(FiveCardCategory::StraightFlush)
    );
    assert_eq!(royal_clubs.five_card_category(), Some(FiveCardCategory::RoyalFlush));

    // Straight order under AceHigh: A-2-3-4-5 < 2-3-4-5-6 < ... < 10-J-Q-K-A
    assert!(can_beat(&straight_two_low, &straight_wheel, &rules));
    assert!(can_beat(&straight_broadway, &straight_two_low, &rules));

    // Invalid wrap-around straights
    assert!(classify_combo(&cards(&["JC", "QD", "KH", "AS", "2C"]), &rules).is_err());
    assert!(classify_combo(&cards(&["QC", "KD", "AH", "2S", "3C"]), &rules).is_err());
    assert!(classify_combo(&cards(&["KC", "AD", "2H", "3S", "4C"]), &rules).is_err());

    // Flush tie-break: rank-first (K of clubs beats Q of diamonds!), then suit when ranks tie
    assert!(can_beat(&flush_high, &flush_low, &rules));
    assert!(can_beat(&flush_tie_suit, &flush_high, &rules));

    // Strict ladder across all 5-card categories
    let ladder = [
        &straight_wheel,
        &straight_two_low,
        &straight_broadway,
        &flush_low,
        &flush_high,
        &flush_tie_suit,
        &full_house_low,
        &full_house_high,
        &quads_low,
        &quads_high,
        &straight_flush_low,
        &straight_flush_high,
        &royal_clubs,
        &royal_diamonds,
    ];
    for pair in ladder.windows(2) {
        assert!(can_beat(pair[1], pair[0], &rules), "expected {pair:?}");
        assert!(
            !can_beat(pair[0], pair[1], &rules),
            "expected reverse false for {pair:?}"
        );
        assert!(
            pair[1].rank_score().unwrap() > pair[0].rank_score().unwrap(),
            "expected strictly rising rank_score for {pair:?}"
        );
    }

    // Strict card-count matching when bombs_enabled == false
    let single_two = classify_combo(&cards(&["2D"]), &rules).unwrap();
    assert!(!can_beat(&quads_high, &single_two, &rules));
}

#[test]
fn flush_tiebreak_rank_first_vs_suit_first() {
    let rank_first = PusoyDosRules {
        flush_tiebreak: FlushTiebreak::RankFirst,
        ..default_rules()
    };
    let suit_first = PusoyDosRules {
        flush_tiebreak: FlushTiebreak::SuitFirst,
        ..default_rules()
    };

    let low_diamonds = cards(&["3D", "5D", "7D", "9D", "QD"]);
    let high_clubs = cards(&["3C", "5C", "7C", "9C", "KC"]);
    let high_spades = cards(&["3S", "5S", "7S", "9S", "KS"]);
    let high_hearts = cards(&["3H", "5H", "7H", "9H", "KH"]);
    let higher_second_clubs = cards(&["3C", "5C", "7C", "10C", "KC"]);

    // Rank-first: K-high clubs beats Q-high diamonds; kicker rank beats suit tie
    let rf_low_d = classify_combo(&low_diamonds, &rank_first).unwrap();
    let rf_high_c = classify_combo(&high_clubs, &rank_first).unwrap();
    let rf_kicker_c = classify_combo(&higher_second_clubs, &rank_first).unwrap();
    let rf_high_s = classify_combo(&high_spades, &rank_first).unwrap();
    assert!(can_beat(&rf_high_c, &rf_low_d, &rank_first));
    assert!(can_beat(&rf_kicker_c, &rf_high_c, &rank_first));
    assert!(can_beat(&rf_high_s, &rf_high_c, &rank_first));

    // Suit-first: Filipino order C < S < H < D overrides rank!
    let sf_low_d = classify_combo(&low_diamonds, &suit_first).unwrap();
    let sf_high_c = classify_combo(&high_clubs, &suit_first).unwrap();
    let sf_high_s = classify_combo(&high_spades, &suit_first).unwrap();
    let sf_high_h = classify_combo(&high_hearts, &suit_first).unwrap();
    let sf_kicker_c = classify_combo(&higher_second_clubs, &suit_first).unwrap();

    assert!(can_beat(&sf_high_s, &sf_high_c, &suit_first));
    assert!(can_beat(&sf_high_h, &sf_high_s, &suit_first));
    assert!(can_beat(&sf_low_d, &sf_high_h, &suit_first));
    assert!(!can_beat(&sf_high_c, &sf_low_d, &suit_first));
    // Within the same suit, ranks descending still break ties.
    assert!(can_beat(&sf_kicker_c, &sf_high_c, &suit_first));

    // Flush category boundaries stay intact under suit_first.
    let straight_broadway = classify_combo(&cards(&["10C", "JD", "QH", "KS", "AC"]), &suit_first).unwrap();
    let full_house_low = classify_combo(&cards(&["3C", "3S", "3H", "4D", "4S"]), &suit_first).unwrap();
    assert!(can_beat(&sf_high_c, &straight_broadway, &suit_first));
    assert!(can_beat(&full_house_low, &sf_low_d, &suit_first));
}

#[test]
fn straight_hierarchy_ace_high_vs_two_high() {
    let ace_high = PusoyDosRules {
        straight_order: StraightOrder::AceHigh,
        ..default_rules()
    };
    let two_high = PusoyDosRules {
        straight_order: StraightOrder::AceLow,
        ..default_rules()
    };

    let s_3_7 = cards(&["3C", "4D", "5H", "6S", "7C"]);
    let s_9_k = cards(&["9C", "10D", "JH", "QS", "KC"]);
    let s_broadway = cards(&["10C", "JD", "QH", "KS", "AC"]);
    let s_wheel = cards(&["AC", "2D", "3H", "4S", "5C"]);
    let s_2_6 = cards(&["2C", "3D", "4H", "5S", "6C"]);

    // Default (AceHigh): A-2-3-4-5 < 2-3-4-5-6 < 3-4-5-6-7 < ... < 9-10-J-Q-K < 10-J-Q-K-A
    let ah_order = [
        classify_combo(&s_wheel, &ace_high).unwrap(),
        classify_combo(&s_2_6, &ace_high).unwrap(),
        classify_combo(&s_3_7, &ace_high).unwrap(),
        classify_combo(&s_9_k, &ace_high).unwrap(),
        classify_combo(&s_broadway, &ace_high).unwrap(),
    ];
    for pair in ah_order.windows(2) {
        assert!(can_beat(&pair[1], &pair[0], &ace_high));
        assert!(pair[1].rank_score().unwrap() > pair[0].rank_score().unwrap());
    }

    // TwoHigh (ace_low): 3-4-5-6-7 < ... < 9-10-J-Q-K < 10-J-Q-K-A < A-2-3-4-5 < 2-3-4-5-6
    let th_order = [
        classify_combo(&s_3_7, &two_high).unwrap(),
        classify_combo(&s_9_k, &two_high).unwrap(),
        classify_combo(&s_broadway, &two_high).unwrap(),
        classify_combo(&s_wheel, &two_high).unwrap(),
        classify_combo(&s_2_6, &two_high).unwrap(),
    ];
    for pair in th_order.windows(2) {
        assert!(can_beat(&pair[1], &pair[0], &two_high), "expected {pair:?}");
        assert!(
            pair[1].rank_score().unwrap() > pair[0].rank_score().unwrap(),
            "expected rising score for {pair:?}"
        );
    }

    // Under AceLow, suited 2-3-4-5-6 is the highest straight flush and beats suited 10-J-Q-K-A.
    let sf_9_k = classify_combo(&cards(&["9C", "10C", "JC", "QC", "KC"]), &two_high).unwrap();
    let sf_2_6 = classify_combo(&cards(&["2C", "3C", "4C", "5C", "6C"]), &two_high).unwrap();
    let sf_broadway = classify_combo(&cards(&["10C", "JC", "QC", "KC", "AC"]), &two_high).unwrap();
    assert!(can_beat(&sf_2_6, &sf_9_k, &two_high));
    assert!(can_beat(&sf_2_6, &sf_broadway, &two_high));
    assert!(can_beat(&sf_broadway, &sf_9_k, &two_high));
}

#[test]
fn bombs_toggle_controls_beating_a_single_two() {
    let bombs_off = PusoyDosRules {
        bombs_enabled: false,
        ..default_rules()
    };
    let bombs_on = PusoyDosRules {
        bombs_enabled: true,
        ..default_rules()
    };

    let single_two_c = classify_combo(&cards(&["2C"]), &bombs_on).unwrap();
    let single_two_d = classify_combo(&cards(&["2D"]), &bombs_on).unwrap();
    let single_ace_d = classify_combo(&cards(&["AD"]), &bombs_on).unwrap();
    let pair_twos = classify_combo(&cards(&["2C", "2S"]), &bombs_on).unwrap();
    let triple_twos = classify_combo(&cards(&["2C", "2S", "2H"]), &bombs_on).unwrap();

    let quads = classify_combo(&cards(&["4C", "4S", "4H", "4D", "3C"]), &bombs_on).unwrap();
    let straight_flush = classify_combo(&cards(&["3H", "4H", "5H", "6H", "7H"]), &bombs_on).unwrap();
    let royal_flush = classify_combo(&cards(&["10S", "JS", "QS", "KS", "AS"]), &bombs_on).unwrap();
    let straight = classify_combo(&cards(&["3C", "4D", "5H", "6S", "7C"]), &bombs_on).unwrap();
    let flush = classify_combo(&cards(&["3D", "5D", "7D", "9D", "KD"]), &bombs_on).unwrap();
    let full_house = classify_combo(&cards(&["AC", "AS", "AH", "2C", "2S"]), &bombs_on).unwrap();

    // Off: no 5-card combo may beat a single 2.
    assert!(!can_beat(&quads, &single_two_c, &bombs_off));
    assert!(!can_beat(&straight_flush, &single_two_d, &bombs_off));
    assert!(!can_beat(&royal_flush, &single_two_d, &bombs_off));

    // On: Four-of-a-Kind+kicker, Straight Flush, and Royal Flush bomb a single 2 of any suit.
    assert!(can_beat(&quads, &single_two_c, &bombs_on));
    assert!(can_beat(&quads, &single_two_d, &bombs_on));
    assert!(can_beat(&straight_flush, &single_two_d, &bombs_on));
    assert!(can_beat(&royal_flush, &single_two_d, &bombs_on));

    // Non-bomb 5-card hands cannot bomb a single 2.
    assert!(!can_beat(&straight, &single_two_d, &bombs_on));
    assert!(!can_beat(&flush, &single_two_d, &bombs_on));
    assert!(!can_beat(&full_house, &single_two_d, &bombs_on));

    // Bombs only apply to a single 2, NOT a single A, pair of 2s, or triple 2s.
    assert!(!can_beat(&quads, &single_ace_d, &bombs_on));
    assert!(!can_beat(&straight_flush, &single_ace_d, &bombs_on));
    assert!(!can_beat(&quads, &pair_twos, &bombs_on));
    assert!(!can_beat(&straight_flush, &pair_twos, &bombs_on));
    assert!(!can_beat(&royal_flush, &triple_twos, &bombs_on));

    // Once bombed in play, subsequent plays must beat the 5-card bomb normally as a 5-card combo.
    let seat_ids = [1, 2, 3];
    let seats = [
        SeatSnapshot {
            id: 1,
            player_id: 10,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 2,
            player_id: 20,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 3,
            player_id: 30,
            status: SeatStatus::Active,
        },
    ];
    let mut deck = app::games::cards::standard_deck();
    // Place cards explicitly in hands via deal_game then override private hands for clarity.
    let mut state = deal_game(&seat_ids, std::mem::take(&mut deck), &bombs_on).unwrap();
    state.private.hands.insert(1, cards(&["2C", "3C", "4C"]));
    state
        .private
        .hands
        .insert(2, cards(&["4S", "4H", "4D", "4C", "5C", "2D"]));
    state
        .private
        .hands
        .insert(3, cards(&["3H", "4H", "5H", "6H", "7H", "2S"]));
    state.public.opening_card = cards(&["2C"])[0];
    state.public.must_include_card = Some(cards(&["2C"])[0]);
    state.public.current_seat_id = Some(1);
    state.public.control_seat_id = Some(1);

    // Seat 1 leads single 2C.
    let out1 = apply_play(state, &seats, 1, &cards(&["2C"])).unwrap();
    // Seat 2 bombs 2C with Four-of-a-Kind 4s + 5C.
    let out2 = apply_play(out1.state, &seats, 2, &cards(&["4S", "4H", "4D", "4C", "5C"])).unwrap();
    // Seat 3 cannot respond with a single 2S anymore — trick is now a 5-card combo!
    let err = apply_play(out2.state.clone(), &seats, 3, &cards(&["2S"])).unwrap_err();
    assert_eq!(err, PlayError::WrongCardCount { expected: 5 });
    // Seat 3 beats the Four-of-a-Kind bomb with a Straight Flush!
    let out3 = apply_play(out2.state, &seats, 3, &cards(&["3H", "4H", "5H", "6H", "7H"])).unwrap();
    assert_eq!(out3.combo.five_card_category(), Some(FiveCardCategory::StraightFlush));
}

fn three_seats() -> [SeatSnapshot; 3] {
    [
        SeatSnapshot {
            id: 1,
            player_id: 10,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 2,
            player_id: 20,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 3,
            player_id: 30,
            status: SeatStatus::Active,
        },
    ]
}

#[test]
fn play_to_last_locks_placements_and_transfers_control_clockwise_on_exit_play() {
    let rules = PusoyDosRules {
        end_mode: EndMode::PlayToLast,
        ..default_rules()
    };
    let seats = three_seats();
    let mut state = deal_game(&[1, 2, 3], app::games::cards::standard_deck(), &rules).unwrap();
    state.private.hands.insert(1, cards(&["3C"]));
    state.private.hands.insert(2, cards(&["4C", "5C"]));
    state.private.hands.insert(3, cards(&["6C", "7C"]));
    state.public.seat_card_counts.insert(1, 1);
    state.public.seat_card_counts.insert(2, 2);
    state.public.seat_card_counts.insert(3, 2);
    state.public.opening_card = cards(&["3C"])[0];
    state.public.must_include_card = Some(cards(&["3C"])[0]);
    state.public.current_seat_id = Some(1);
    state.public.control_seat_id = Some(1);

    // Seat 1 plays its last card (3C) -> locks in 1st place; match continues!
    let out1 = apply_play(state, &seats, 1, &cards(&["3C"])).unwrap();
    assert!(
        !out1.completed,
        "PlayToLast must continue with 2 active seats remaining"
    );
    assert_eq!(out1.state.public.phase, "playing");
    assert_eq!(out1.state.public.finished_seat_ids, vec![1]);
    assert_eq!(out1.state.public.standings.len(), 1);
    assert_eq!(out1.state.public.standings[0].seat_id, 1);
    assert_eq!(out1.state.public.standings[0].placement, 1);
    assert_eq!(out1.state.public.standings[0].outcome, SeatOutcome::Win);
    assert_eq!(out1.state.public.current_seat_id, Some(2));

    // Seat 2 passes, Seat 3 passes -> all remaining active players passed on Seat 1's exit play.
    // Control must transfer clockwise to Seat 2 (skipping exited Seat 1)!
    let (after_p2, cleared_p2) = apply_pass(out1.state, &seats, 2).unwrap();
    assert!(!cleared_p2);
    assert_eq!(after_p2.public.current_seat_id, Some(3));

    let (after_p3, cleared_p3) = apply_pass(after_p2, &seats, 3).unwrap();
    assert!(cleared_p3, "trick should clear when all remaining active seats pass");
    assert!(after_p3.public.trick.is_none());
    assert_eq!(after_p3.public.control_seat_id, Some(2));
    assert_eq!(after_p3.public.current_seat_id, Some(2));

    // Seat 2 leads 4C, Seat 3 passes (trick clears back to Seat 2).
    let out2 = apply_play(after_p3, &seats, 2, &cards(&["4C"])).unwrap();
    assert!(!out2.completed);
    assert_eq!(out2.state.public.current_seat_id, Some(3));
    let (after_p3_again, cleared_again) = apply_pass(out2.state, &seats, 3).unwrap();
    assert!(cleared_again);
    assert_eq!(after_p3_again.public.current_seat_id, Some(2));

    // Seat 2 plays final card 5C -> locks 2nd place, Seat 3 gets 3rd automatically, match completes!
    let final_out = apply_play(after_p3_again, &seats, 2, &cards(&["5C"])).unwrap();
    assert!(final_out.completed);
    assert_eq!(final_out.winner_player_id, Some(10));
    assert_eq!(final_out.state.public.phase, "completed");
    assert_eq!(final_out.standings.len(), 3);
    assert_eq!(final_out.standings[0].seat_id, 1);
    assert_eq!(final_out.standings[0].placement, 1);
    assert_eq!(final_out.standings[0].outcome, SeatOutcome::Win);
    assert_eq!(final_out.standings[1].seat_id, 2);
    assert_eq!(final_out.standings[1].placement, 2);
    assert_eq!(final_out.standings[1].outcome, SeatOutcome::Loss);
    assert_eq!(final_out.standings[1].cards_remaining, 0);
    assert_eq!(final_out.standings[2].seat_id, 3);
    assert_eq!(final_out.standings[2].placement, 3);
    assert_eq!(final_out.standings[2].outcome, SeatOutcome::Loss);
    assert_eq!(final_out.standings[2].cards_remaining, 2);
}

#[test]
fn play_to_last_skips_exited_seat_when_beaten_and_handles_skip_and_forfeit() {
    let rules = PusoyDosRules {
        end_mode: EndMode::PlayToLast,
        ..default_rules()
    };
    let seats = [
        SeatSnapshot {
            id: 1,
            player_id: 10,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 2,
            player_id: 20,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 3,
            player_id: 30,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 4,
            player_id: 40,
            status: SeatStatus::Active,
        },
    ];
    let mut state = deal_game(&[1, 2, 3, 4], app::games::cards::standard_deck(), &rules).unwrap();
    state.private.hands.insert(1, cards(&["3C"]));
    state.private.hands.insert(2, cards(&["4C", "9C"]));
    state.private.hands.insert(3, cards(&["5C", "8C"]));
    state.private.hands.insert(4, cards(&["6C", "7C"]));
    state.public.opening_card = cards(&["3C"])[0];
    state.public.must_include_card = Some(cards(&["3C"])[0]);
    state.public.current_seat_id = Some(1);
    state.public.control_seat_id = Some(1);

    // Seat 1 exits with 3C.
    let out1 = apply_play(state, &seats, 1, &cards(&["3C"])).unwrap();
    assert!(!out1.completed);
    // Seat 2 beats with 4C, Seat 3 passes, Host skips Seat 4 -> trick clears back to Seat 2 (skipping exited Seat 1).
    let out2 = apply_play(out1.state, &seats, 2, &cards(&["4C"])).unwrap();
    let (after_p3, cleared) = apply_pass(out2.state, &seats, 3).unwrap();
    assert!(!cleared);
    let (after_skip4, cleared_skip) = apply_skip(after_p3, &seats, 4);
    assert!(cleared_skip);
    assert_eq!(after_skip4.public.current_seat_id, Some(2));
    assert_eq!(after_skip4.public.control_seat_id, Some(2));

    // Seat 2 finishes 2nd with 9C.
    let out3 = apply_play(after_skip4, &seats, 2, &cards(&["9C"])).unwrap();
    assert!(!out3.completed);
    assert_eq!(out3.state.public.finished_seat_ids, vec![1, 2]);
    assert_eq!(out3.state.public.current_seat_id, Some(3));

    // Forfeit Seat 4 -> only Seat 3 remains playing -> match completes, winner stays Seat 1 (1st place)!
    let mut updated_seats = seats;
    updated_seats[3].status = SeatStatus::Forfeited;
    let forfeit_out = apply_forfeit(out3.state, &updated_seats, 4);
    assert!(forfeit_out.completed);
    assert_eq!(forfeit_out.winner_player_id, Some(10));
    assert_eq!(forfeit_out.standings[0].seat_id, 1);
    assert_eq!(forfeit_out.standings[0].placement, 1);
    assert_eq!(forfeit_out.standings[0].outcome, SeatOutcome::Win);
    assert_eq!(forfeit_out.standings[1].seat_id, 2);
    assert_eq!(forfeit_out.standings[1].placement, 2);
    assert_eq!(forfeit_out.standings[1].outcome, SeatOutcome::Loss);
    assert_eq!(forfeit_out.standings[2].seat_id, 3);
    assert_eq!(forfeit_out.standings[2].placement, 3);
    assert_eq!(forfeit_out.standings[2].outcome, SeatOutcome::Loss);
    assert_eq!(forfeit_out.standings[3].seat_id, 4);
    assert_eq!(forfeit_out.standings[3].placement, 4);
    assert_eq!(forfeit_out.standings[3].outcome, SeatOutcome::Forfeited);
}

#[test]
fn ace_low_suited_two_to_six_beats_suited_broadway_and_ranks_higher() {
    let ace_low = PusoyDosRules {
        straight_order: StraightOrder::AceLow,
        ..default_rules()
    };
    let ace_high = PusoyDosRules {
        straight_order: StraightOrder::AceHigh,
        ..default_rules()
    };

    let sf_two_six = classify_combo(&cards(&["2C", "3C", "4C", "5C", "6C"]), &ace_low).unwrap();
    let sf_wheel = classify_combo(&cards(&["AC", "2C", "3C", "4C", "5C"]), &ace_low).unwrap();
    let sf_broadway = classify_combo(&cards(&["10D", "JD", "QD", "KD", "AD"]), &ace_low).unwrap();

    assert_eq!(sf_two_six.five_card_category(), Some(FiveCardCategory::StraightFlush));
    assert_eq!(sf_wheel.five_card_category(), Some(FiveCardCategory::StraightFlush));
    assert_eq!(sf_broadway.five_card_category(), Some(FiveCardCategory::StraightFlush));

    assert!(can_beat(&sf_two_six, &sf_broadway, &ace_low));
    assert!(can_beat(&sf_wheel, &sf_broadway, &ace_low));
    assert!(can_beat(&sf_two_six, &sf_wheel, &ace_low));
    assert!(sf_two_six.rank_score() > sf_wheel.rank_score());
    assert!(sf_wheel.rank_score() > sf_broadway.rank_score());

    // Under AceHigh, suited 10-J-Q-K-A remains a Royal Flush and beats suited 2-3-4-5-6.
    let rf_broadway = classify_combo(&cards(&["10C", "JC", "QC", "KC", "AC"]), &ace_high).unwrap();
    let sf_two_six_ah = classify_combo(&cards(&["2D", "3D", "4D", "5D", "6D"]), &ace_high).unwrap();
    assert_eq!(rf_broadway.five_card_category(), Some(FiveCardCategory::RoyalFlush));
    assert_eq!(
        sf_two_six_ah.five_card_category(),
        Some(FiveCardCategory::StraightFlush)
    );
    assert!(can_beat(&rf_broadway, &sf_two_six_ah, &ace_high));
    assert!(rf_broadway.rank_score() > sf_two_six_ah.rank_score());
}

#[test]
fn forfeit_on_already_finished_seat_is_ignored_and_preserves_winner_outcome() {
    let rules = PusoyDosRules {
        end_mode: EndMode::PlayToLast,
        ..default_rules()
    };
    let seats = [
        SeatSnapshot {
            id: 1,
            player_id: 10,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 2,
            player_id: 20,
            status: SeatStatus::Active,
        },
        SeatSnapshot {
            id: 3,
            player_id: 30,
            status: SeatStatus::Active,
        },
    ];
    let mut state = deal_game(&[1, 2, 3], standard_deck(), &rules).unwrap();
    state.private.hands.insert(1, cards(&["3C"]));
    state.private.hands.insert(2, cards(&["4S", "5S"]));
    state.private.hands.insert(3, cards(&["6H", "7H"]));
    state.public.opening_card = cards(&["3C"])[0];
    state.public.must_include_card = Some(cards(&["3C"])[0]);
    state.public.current_seat_id = Some(1);
    state.public.control_seat_id = Some(1);

    let out1 = apply_play(state, &seats, 1, &cards(&["3C"])).unwrap();
    assert!(!out1.completed);
    assert_eq!(out1.state.public.finished_seat_ids, vec![1]);

    // Skipping or forfeiting an already-finished seat must be ignored.
    let (after_skip, skip_cleared) = apply_skip(out1.state.clone(), &seats, 1);
    assert!(!skip_cleared);
    assert_eq!(after_skip, out1.state);

    let after_forfeit = apply_forfeit(out1.state.clone(), &seats, 1);
    assert!(!after_forfeit.completed);
    assert_eq!(after_forfeit.state, out1.state);

    // Even defensively, completing the match with Seat 1 marked Forfeited preserves "win" for 1st finished seat.
    let mut corrupted_seats = seats;
    corrupted_seats[0].status = SeatStatus::Forfeited;
    corrupted_seats[2].status = SeatStatus::Forfeited;
    let finish_out = apply_forfeit(out1.state, &corrupted_seats, 3);
    assert!(finish_out.completed);
    assert_eq!(finish_out.standings[0].seat_id, 1);
    assert_eq!(finish_out.standings[0].placement, 1);
    assert_eq!(finish_out.standings[0].outcome, SeatOutcome::Win);
}
