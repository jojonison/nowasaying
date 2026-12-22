use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde::Serialize;

use super::{SeatFinalization, complete_match_in_tx, lock_active_match};
use crate::actions::rooms;
use crate::events::MatchUpdated;
use crate::games::wordy::{
    RackGenerator, RoundOutcome, RoundResult, Wordlist, WordyMatchState, WordyMySubmission, WordyPhase,
    advance_if_due as engine_advance_if_due, apply_forfeit, apply_submission, build_initial_state, mark_ready,
    project_my_submission,
};
use crate::models::{GameKind, GameMatch, MatchStatus, Room, Seat, SeatStatus, WordySettings, WordySubmission};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordySubmitOutcome {
    pub outcome: &'static str,
    pub phase: WordyPhase,
    pub round_number: u32,
    pub my_submission: Option<WordyMySubmission>,
    pub accepted: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordyReadyOutcome {
    pub phase: WordyPhase,
    pub round_number: u32,
    pub ready_player_ids: Vec<u64>,
    pub changed: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordySyncOutcome {
    pub changed: bool,
    pub status: MatchStatus,
    pub phase: WordyPhase,
    pub round_number: u32,
    pub server_now_ms: i64,
}

pub(super) fn initial_state_json(
    player_ids: &[u64],
    settings: WordySettings,
    now_ms: i64,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<serde_json::Value> {
    let state = build_initial_state(player_ids, settings, now_ms, rack_generator);
    Ok(serde_json::to_value(state)?)
}

pub(super) fn parse_state(game_match: &GameMatch) -> laravel::Result<WordyMatchState> {
    Ok(serde_json::from_value(game_match.state.clone())?)
}

pub(super) async fn submit(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    word: &str,
    lock: bool,
    wordlist: &dyn Wordlist,
) -> laravel::Result<WordySubmitOutcome> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();

    let (outcome, event) = db::transaction(async |_| {
        let (mut game_match, seats) = lock_active_match(room.id, match_id, GameKind::Wordy).await?;
        require_active_seat(&seats, player_id)?;

        let mut state = parse_state(&game_match)?;
        let now = laravel::now().timestamp();
        let action = apply_submission(&mut state, player_id, word, lock, now.as_millisecond(), wordlist);
        let my_submission = project_my_submission(&state, player_id);

        let event = if action.outcome != RoundOutcome::NoChange
            && action.outcome != RoundOutcome::SubmissionIgnoredAlreadyLocked
        {
            let reason = match action.outcome {
                RoundOutcome::SubmissionSaved => "submission_saved",
                RoundOutcome::SubmissionLocked => "submission_locked",
                RoundOutcome::SubmissionIgnoredLate => "revealed",
                RoundOutcome::Revealed { completed: true } => "completed",
                RoundOutcome::Revealed { completed: false } => "revealed",
                _ => "updated",
            };

            Some(
                persist_state_in_tx(
                    &room_code,
                    &mut game_match,
                    &seats,
                    &state,
                    action.revealed_round.as_ref(),
                    now,
                    reason,
                )
                .await?,
            )
        } else {
            None
        };

        let outcome_str = match action.outcome {
            RoundOutcome::SubmissionSaved => "saved",
            RoundOutcome::SubmissionLocked => "locked",
            RoundOutcome::SubmissionIgnoredLate => "ignored_late",
            RoundOutcome::SubmissionIgnoredAlreadyLocked => "ignored_already_locked",
            RoundOutcome::Revealed { .. } => "revealed",
            _ => "no_change",
        };

        let outcome = WordySubmitOutcome {
            outcome: outcome_str,
            phase: state.public.phase,
            round_number: state.public.round_number,
            my_submission,
            accepted: !matches!(
                action.outcome,
                RoundOutcome::SubmissionIgnoredLate
                    | RoundOutcome::SubmissionIgnoredAlreadyLocked
                    | RoundOutcome::NoChange
            ),
        };

        Ok::<_, laravel::Error>((outcome, event))
    })
    .await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(outcome)
}

pub(super) async fn ready(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<WordyReadyOutcome> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();

    let (outcome, event) = db::transaction(async |_| {
        let (mut game_match, seats) = lock_active_match(room.id, match_id, GameKind::Wordy).await?;
        require_active_seat(&seats, player_id)?;

        let mut state = parse_state(&game_match)?;
        let now = laravel::now().timestamp();
        let action = mark_ready(&mut state, player_id, now.as_millisecond(), rack_generator);

        let event = if action.outcome != RoundOutcome::NoChange {
            let reason = match action.outcome {
                RoundOutcome::NextRoundStarted => "round_started",
                _ => "player_ready",
            };
            Some(persist_state_in_tx(&room_code, &mut game_match, &seats, &state, None, now, reason).await?)
        } else {
            None
        };

        let outcome = WordyReadyOutcome {
            phase: state.public.phase,
            round_number: state.public.round_number,
            ready_player_ids: state.public.ready_player_ids,
            changed: action.outcome != RoundOutcome::NoChange,
        };

        Ok::<_, laravel::Error>((outcome, event))
    })
    .await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(outcome)
}

pub(super) async fn sync(
    raw_code: &str,
    match_id: u64,
    player_id: u64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<WordySyncOutcome> {
    let (room, _) = rooms::require_open_member_room(raw_code, player_id, "You are not a member of this room.").await?;
    let room_code = room.code.clone();

    let (outcome, event) = db::transaction(async |_| {
        let Some(mut game_match) = GameMatch::query()
            .filter(GameMatch::id.eq(match_id) & GameMatch::room_id.eq(room.id) & GameMatch::game.eq(GameKind::Wordy))
            .lock_for_update()
            .first()
            .await?
        else {
            laravel::abort!(404, "Wordy match not found in this room.");
        };

        let now = laravel::now().timestamp();
        let now_ms = now.as_millisecond();

        if game_match.status != MatchStatus::Active {
            let state = parse_state(&game_match)?;
            return Ok::<_, laravel::Error>((
                WordySyncOutcome {
                    changed: false,
                    status: game_match.status,
                    phase: state.public.phase,
                    round_number: state.public.round_number,
                    server_now_ms: now_ms,
                },
                None,
            ));
        }

        let seats = game_match.seats_in_order().await?;
        let mut state = parse_state(&game_match)?;
        let action = engine_advance_if_due(&mut state, now_ms, wordlist, rack_generator);
        let changed = action.outcome != RoundOutcome::NoChange;

        let event = if changed {
            let reason = match action.outcome {
                RoundOutcome::Revealed { completed: true } => "completed",
                RoundOutcome::Revealed { completed: false } => "revealed",
                RoundOutcome::NextRoundStarted => "round_started",
                _ => "synced",
            };
            Some(
                persist_state_in_tx(
                    &room_code,
                    &mut game_match,
                    &seats,
                    &state,
                    action.revealed_round.as_ref(),
                    now,
                    reason,
                )
                .await?,
            )
        } else {
            None
        };

        Ok((
            WordySyncOutcome {
                changed,
                status: game_match.status,
                phase: state.public.phase,
                round_number: state.public.round_number,
                server_now_ms: now_ms,
            },
            event,
        ))
    })
    .await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(outcome)
}

pub async fn advance_if_due(
    room: &Room,
    active_match: Option<GameMatch>,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<Option<GameMatch>> {
    let Some(game_match) = active_match else {
        return Ok(None);
    };
    if game_match.game != GameKind::Wordy || game_match.status != MatchStatus::Active {
        return Ok(Some(game_match));
    }

    let state = parse_state(&game_match)?;
    let now_ms = laravel::now().timestamp().as_millisecond();
    let due = match state.public.phase {
        WordyPhase::Playing => now_ms > state.public.grace_ends_at_ms,
        WordyPhase::BetweenRounds => state.public.next_round_at_ms.is_some_and(|deadline| now_ms >= deadline),
        WordyPhase::Completed => false,
    };
    if !due {
        return Ok(Some(game_match));
    }

    let room_code = room.code.clone();
    let match_id = game_match.id;
    let (updated, event) = db::transaction(async |_| {
        let Some(mut locked_match) = GameMatch::query()
            .filter(GameMatch::id.eq(match_id) & GameMatch::room_id.eq(room.id) & GameMatch::game.eq(GameKind::Wordy))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok::<_, laravel::Error>((None, None));
        };
        if locked_match.status != MatchStatus::Active {
            return Ok((None, None));
        }

        let seats = locked_match.seats_in_order().await?;
        let mut locked_state = parse_state(&locked_match)?;
        let now = laravel::now().timestamp();
        let action = engine_advance_if_due(&mut locked_state, now.as_millisecond(), wordlist, rack_generator);
        if action.outcome == RoundOutcome::NoChange {
            return Ok((Some(locked_match), None));
        }

        let reason = match action.outcome {
            RoundOutcome::Revealed { completed: true } => "completed",
            RoundOutcome::Revealed { completed: false } => "revealed",
            RoundOutcome::NextRoundStarted => "round_started",
            _ => "synced",
        };
        let event = persist_state_in_tx(
            &room_code,
            &mut locked_match,
            &seats,
            &locked_state,
            action.revealed_round.as_ref(),
            now,
            reason,
        )
        .await?;

        let active = if locked_match.status == MatchStatus::Active {
            Some(locked_match)
        } else {
            None
        };
        Ok((active, Some(event)))
    })
    .await?;

    if let Some(event) = event {
        event.dispatch().await?;
    }

    Ok(updated)
}

pub(super) async fn forfeit_in_tx(
    room_code: &str,
    mut game_match: GameMatch,
    forfeited_player_id: u64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<Option<MatchUpdated>> {
    let seats = game_match.seats_in_order().await?;
    let mut state = parse_state(&game_match)?;
    let now = laravel::now().timestamp();
    let action = apply_forfeit(
        &mut state,
        forfeited_player_id,
        now.as_millisecond(),
        wordlist,
        rack_generator,
    );
    if action.outcome == RoundOutcome::NoChange {
        return Ok(Some(MatchUpdated {
            code: room_code.to_string(),
            match_id: game_match.id,
            status: "active".into(),
            reason: "seat_forfeited".into(),
        }));
    }

    let reason = match action.outcome {
        RoundOutcome::Forfeited { completed: true } => "completed",
        _ => "seat_forfeited",
    };

    let event = persist_state_in_tx(
        room_code,
        &mut game_match,
        &seats,
        &state,
        action.revealed_round.as_ref(),
        now,
        reason,
    )
    .await?;

    Ok(Some(event))
}

async fn persist_state_in_tx(
    room_code: &str,
    game_match: &mut GameMatch,
    seats: &[Seat],
    state: &WordyMatchState,
    revealed_round: Option<&RoundResult>,
    now: Timestamp,
    reason: &str,
) -> laravel::Result<MatchUpdated> {
    if let Some(round) = revealed_round {
        for result in &round.results {
            if result.word.is_empty() {
                continue;
            }
            create!(WordySubmission {
                match_id: game_match.id,
                player_id: result.player_id,
                round_number: round.round_number as i32,
                word: &result.word,
                length: result.length as i32,
                is_valid: result.is_valid,
                is_winner: result.is_winner,
            })
            .await?;
        }
    }

    let state_json = serde_json::to_value(state)?;
    if state.public.phase == WordyPhase::Completed {
        let seat_updates: Vec<SeatFinalization> = seats
            .iter()
            .filter_map(|seat| {
                let entry = state.public.standings.iter().find(|e| e.player_id == seat.player_id)?;
                Some(SeatFinalization {
                    seat_id: seat.id,
                    placement: entry.placement,
                    outcome: entry.outcome,
                    cards_remaining: None,
                })
            })
            .collect();

        return complete_match_in_tx(
            room_code,
            game_match,
            state_json,
            state.public.winner_player_id,
            &seat_updates,
            now,
        )
        .await;
    }

    update!(game_match { state: state_json }).await?;

    Ok(MatchUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        status: "active".into(),
        reason: reason.into(),
    })
}

fn require_active_seat(seats: &[Seat], player_id: u64) -> laravel::Result<()> {
    let is_active = seats
        .iter()
        .any(|s| s.player_id == player_id && s.status == SeatStatus::Active);
    if !is_active {
        laravel::abort!(403, "Only active seated players can perform this action.");
    }
    Ok(())
}
