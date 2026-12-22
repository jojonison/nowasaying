use app::games::cards::{Card, DeckShuffler, FixedDeckShuffler, Rank, Suit, standard_deck};
use app::games::pusoy_dos::{
    EndMode, FiveCardCategory, FlushTiebreak, PusoyDosRules, StraightOrder, can_beat, classify_combo, deal_game,
    pusoy_rank_cmp,
};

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
