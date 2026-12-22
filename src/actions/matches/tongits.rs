use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use super::{SeatFinalization, complete_match_in_tx, lock_active_match, lock_active_turn_seat};
use crate::actions::rooms;
use crate::events::MatchUpdated;
use crate::games::cards::{Card, DeckShuffler, standard_deck};
use crate::games::tongits::{
    CompletedHandStats, FightResponse, MeldKind, TongitsError, TongitsPhase, TongitsState, TongitsTransition,
    apply_call_fight, apply_discard, apply_draw_stock, apply_expose_meld, apply_fight_response, apply_forfeit,
    apply_pickup_discard, apply_sapaw, apply_skip, deal_next_hand,
};
use crate::models::{GameKind, GameMatch, SeatStatus, TongitsHandResult, TongitsMeld};

pub enum TongitsTurnAction {
    DrawStock,
    PickupDiscard { hand_cards: Vec<Card> },
    ExposeMeld { cards: Vec<Card> },
    Sapaw { meld_id: String, cards: Vec<Card> },
    Discard { card: Card },
    CallFight,
}

impl TongitsTurnAction {
    fn reason(&self) -> &'static str {
        match self {
            Self::DrawStock => "draw_stock",
            Self::PickupDiscard { .. } => "pickup_discard",
            Self::ExposeMeld { .. } => "expose_meld",
            Self::Sapaw { .. } => "sapaw",
            Self::Discard { .. } => "discard",
            Self::CallFight => "fight",
        }
    }

    fn error_field(&self) -> &'static str {
        match self {
            Self::DrawStock => "stock",
            Self::PickupDiscard { .. } | Self::ExposeMeld { .. } => "meld",
            Self::Sapaw { .. } => "sapaw",
            Self::Discard { .. } => "card",
            Self::CallFight => "fight",
        }
    }

    fn apply(self, state: TongitsState, seat_id: u64) -> Result<TongitsTransition, TongitsError> {
        match self {
            Self::DrawStock => apply_draw_stock(state, seat_id),
            Self::PickupDiscard { hand_cards } => apply_pickup_discard(state, seat_id, &hand_cards),
            Self::ExposeMeld { cards } => apply_expose_meld(state, seat_id, &cards),
            Self::Sapaw { meld_id, cards } => apply_sapaw(state, seat_id, &meld_id, &cards),
            Self::Discard { card } => apply_discard(state, seat_id, card),
            Self::CallFight => apply_call_fight(state, seat_id),
        }
    }
}

pub(super) fn parse_state(game_match: &GameMatch) -> laravel::Result<TongitsState> {
    serde_json::from_value(game_match.state.clone())
        .map_err(|err| laravel::Error::msg(format!("Corrupt Tongits state: {err}")))
}

pub(super) async fn turn_action(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    action: TongitsTurnAction,
) -> laravel::Result<String> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();
    let reason = action.reason();
    let field = action.error_field();

    let event = db::transaction(async |_| {
        let (game_match, _seats, acting_seat) =
            lock_active_turn_seat(room.id, match_id, GameKind::Tongits, player_id).await?;
        let state = parse_state(&game_match)?;
        let transition = match action.apply(state, acting_seat.id) {
            Ok(t) => t,
            Err(TongitsError::NotYourTurn) => laravel::abort!(403, "It is not your turn."),
            Err(err) => {
                let msg = err.to_string();
                match field {
                    "stock" => invalid!("stock" => msg),
                    "meld" => invalid!("meld" => msg),
                    "sapaw" => invalid!("sapaw" => msg),
                    "card" => invalid!("card" => msg),
                    _ => invalid!("fight" => msg),
                }
            }
        };
        commit_transition_in_tx(&room_code, game_match, transition, reason).await
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub(super) async fn fight_response(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    decision: &str,
) -> laravel::Result<String> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let parsed_decision = match decision {
        "challenge" => FightResponse::Challenge,
        "fold" => FightResponse::Fold,
        _ => invalid!("decision" => "Invalid Fight response."),
    };
    let room_code = room.code.clone();

    let event = db::transaction(async |_| {
        let (game_match, seats) = lock_active_match(room.id, match_id, GameKind::Tongits).await?;
        let Some(acting_seat) = seats.iter().find(|s| s.player_id == player_id).cloned() else {
            laravel::abort!(403, "Spectators cannot respond to a Fight.");
        };
        if acting_seat.status != SeatStatus::Active {
            laravel::abort!(403, "Your seat is no longer active.");
        }

        let state = parse_state(&game_match)?;
        let transition = match apply_fight_response(state, acting_seat.id, parsed_decision) {
            Ok(t) => t,
            Err(TongitsError::NotFightResponder) => laravel::abort!(403, "You are not a responder in this Fight."),
            Err(err) => invalid!("fight" => err.to_string()),
        };
        commit_transition_in_tx(&room_code, game_match, transition, "fight_response").await
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub(super) async fn next_hand(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    shuffler: &dyn DeckShuffler,
) -> laravel::Result<String> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let mut deck = standard_deck();
    shuffler.shuffle(&mut deck);
    let room_code = room.code.clone();
    let host_id = room.host_id;

    let event = db::transaction(async |_| {
        let (game_match, seats) = lock_active_match(room.id, match_id, GameKind::Tongits).await?;
        let is_seated = seats.iter().any(|s| s.player_id == player_id);
        if !is_seated && host_id != player_id {
            laravel::abort!(403, "Only a seated Player or the Host can start the next hand.");
        }

        let state = parse_state(&game_match)?;
        let transition = match deal_next_hand(state, deck) {
            Ok(t) => t,
            Err(err) => invalid!("hand" => err.to_string()),
        };
        commit_transition_in_tx(&room_code, game_match, transition, "next_hand").await
    })
    .await?;

    event.dispatch().await?;

    Ok(room_code)
}

pub(super) async fn skip_in_tx(room_code: &str, game_match: GameMatch, seat_id: u64) -> laravel::Result<MatchUpdated> {
    let state = parse_state(&game_match)?;
    if state.public.phase == TongitsPhase::HandOver {
        laravel::abort!(422, "Cannot skip turns between Tongits hands.");
    }
    let transition = apply_skip(state, seat_id);
    commit_transition_in_tx(room_code, game_match, transition, "seat_skipped").await
}

pub(super) async fn forfeit_in_tx(
    room_code: &str,
    game_match: GameMatch,
    seat_id: u64,
) -> laravel::Result<Option<MatchUpdated>> {
    let state = parse_state(&game_match)?;
    let transition = apply_forfeit(state, seat_id);
    let event = commit_transition_in_tx(room_code, game_match, transition, "seat_forfeited").await?;
    Ok(Some(event))
}

async fn commit_transition_in_tx(
    room_code: &str,
    mut game_match: GameMatch,
    transition: TongitsTransition,
    action_reason: &str,
) -> laravel::Result<MatchUpdated> {
    let next_state = transition.state;
    if let Some(hand_stats) = transition.completed_hand {
        persist_hand_stats(game_match.id, &hand_stats).await?;
    }

    let state_json = serde_json::to_value(&next_state)
        .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits state: {err}")))?;

    if next_state.public.phase == TongitsPhase::Completed {
        let now = laravel::now().timestamp();
        let seat_updates: Vec<SeatFinalization> = next_state
            .public
            .standings
            .iter()
            .map(|entry| SeatFinalization {
                seat_id: entry.seat_id,
                placement: entry.placement,
                outcome: entry.outcome,
                cards_remaining: None,
            })
            .collect();

        return complete_match_in_tx(
            room_code,
            &mut game_match,
            state_json,
            next_state.public.winner_player_id,
            &seat_updates,
            now,
        )
        .await;
    }

    let next_seat_id = next_state.public.current_seat_id;
    let reason = if next_state.public.phase == TongitsPhase::HandOver {
        "hand_over"
    } else {
        action_reason
    };
    update!(game_match {
        state: state_json,
        current_seat_id: next_seat_id,
    })
    .await?;

    Ok(MatchUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        status: "active".into(),
        reason: reason.into(),
    })
}

async fn persist_hand_stats(match_id: u64, stats: &CompletedHandStats) -> laravel::Result<()> {
    let hand_number = stats.hand_number as i32;
    let turn_count = stats.turn_count as i32;

    for row in &stats.seat_results {
        create!(TongitsHandResult {
            match_id,
            player_id: row.player_id,
            hand_number,
            is_winner: row.is_winner,
            win_method: row.win_method.clone(),
            is_burned: row.is_burned,
            deadwood: row.deadwood as i32,
            turn_count,
        })
        .await?;
    }

    for meld in &stats.exposed_melds {
        let kind = match meld.kind {
            MeldKind::Set => "set",
            MeldKind::Run => "run",
        };
        let cards_json = serde_json::to_value(&meld.cards)
            .map_err(|err| laravel::Error::msg(format!("Failed to serialize Tongits meld cards: {err}")))?;

        create!(TongitsMeld {
            match_id,
            player_id: meld.player_id,
            hand_number,
            kind,
            size: meld.cards.len() as i32,
            cards: cards_json,
        })
        .await?;
    }

    Ok(())
}
