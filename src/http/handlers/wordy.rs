use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::events::{MatchUpdated, WordyUpdated};
use crate::games::wordy::{
    RackGenerator, RoundOutcome, RoundResult, Wordlist, WordyMatchState, WordyMySubmission, WordyPhase,
    WordyPublicState, advance_if_due, apply_forfeit, apply_submission, build_initial_state, mark_ready,
    project_my_submission,
};
use crate::models::{GameKind, GameMatch, MatchStatus, Player, Room, Seat, SeatStatus, WordySettings, WordySubmission};

#[laravel::input]
#[validate(authenticated)]
pub struct SubmitWordyWord {
    #[validate(max_length(64))]
    pub word: Option<String>,
    pub lock: Sometimes<bool>,
}

pub fn initial_match_state(
    player_ids: &[u64],
    settings: WordySettings,
    now_ms: i64,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<serde_json::Value> {
    let state = build_initial_state(player_ids, settings, now_ms, rack_generator);
    Ok(serde_json::to_value(state)?)
}

pub fn parse_state(game_match: &GameMatch) -> laravel::Result<WordyMatchState> {
    Ok(serde_json::from_value(game_match.state.clone())?)
}

pub fn extract_projections(
    game_match: &GameMatch,
    player_id: u64,
) -> laravel::Result<(WordyPublicState, Option<WordyMySubmission>)> {
    let state = parse_state(game_match)?;
    let my_submission = project_my_submission(&state, player_id);
    Ok((state.public, my_submission))
}

pub async fn submit(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    Valid(form): Valid<SubmitWordyWord>,
) -> laravel::Result<Response> {
    let (room, _) = load_room_and_member(&raw_code, player.id).await?;
    let word = form.word.unwrap_or_default();
    let lock = form.lock.present().copied().unwrap_or(false);
    let room_code = room.code.clone();

    let payload = db::transaction(async |_| {
        let mut game_match = load_active_wordy_match_for_update(room.id, match_id).await?;
        let seat = load_active_seat_or_forbidden(game_match.id, player.id).await?;
        let _ = seat;

        let mut state = parse_state(&game_match)?;
        let now = laravel::now().timestamp();
        let now_ms = now.as_millisecond();

        let action = apply_submission(&mut state, player.id, &word, lock, now_ms, &*wordlist);
        let my_submission = project_my_submission(&state, player.id);

        if action.outcome != RoundOutcome::NoChange && action.outcome != RoundOutcome::SubmissionIgnoredAlreadyLocked {
            let reason = match action.outcome {
                RoundOutcome::SubmissionSaved => "submission_saved",
                RoundOutcome::SubmissionLocked => "submission_locked",
                RoundOutcome::SubmissionIgnoredLate => "revealed",
                RoundOutcome::Revealed { completed: true } => "completed",
                RoundOutcome::Revealed { completed: false } => "revealed",
                _ => "updated",
            };

            persist_state_and_side_effects(
                &room_code,
                &mut game_match,
                &state,
                action.revealed_round.as_ref(),
                now,
                reason,
            )
            .await?;
        }

        let outcome_str = match action.outcome {
            RoundOutcome::SubmissionSaved => "saved",
            RoundOutcome::SubmissionLocked => "locked",
            RoundOutcome::SubmissionIgnoredLate => "ignored_late",
            RoundOutcome::SubmissionIgnoredAlreadyLocked => "ignored_already_locked",
            RoundOutcome::Revealed { .. } => "revealed",
            _ => "no_change",
        };

        Ok::<_, laravel::Error>(json!({
            "outcome": outcome_str,
            "phase": state.public.phase,
            "roundNumber": state.public.round_number,
            "mySubmission": my_submission,
            "accepted": !matches!(
                action.outcome,
                RoundOutcome::SubmissionIgnoredLate
                    | RoundOutcome::SubmissionIgnoredAlreadyLocked
                    | RoundOutcome::NoChange
            ),
        }))
    })
    .await?;

    Ok(laravel::http::Json(payload).into_response())
}

pub async fn ready(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    rack_generator: Inject<dyn RackGenerator>,
) -> laravel::Result<Response> {
    let (room, _) = load_room_and_member(&raw_code, player.id).await?;
    let room_code = room.code.clone();

    let payload = db::transaction(async |_| {
        let mut game_match = load_active_wordy_match_for_update(room.id, match_id).await?;
        load_active_seat_or_forbidden(game_match.id, player.id).await?;

        let mut state = parse_state(&game_match)?;
        let now = laravel::now().timestamp();
        let now_ms = now.as_millisecond();

        let action = mark_ready(&mut state, player.id, now_ms, &*rack_generator);
        if action.outcome != RoundOutcome::NoChange {
            let reason = match action.outcome {
                RoundOutcome::NextRoundStarted => "round_started",
                _ => "player_ready",
            };
            persist_state_and_side_effects(&room_code, &mut game_match, &state, None, now, reason).await?;
        }

        Ok::<_, laravel::Error>(json!({
            "phase": state.public.phase,
            "roundNumber": state.public.round_number,
            "readyPlayerIds": state.public.ready_player_ids,
            "changed": action.outcome != RoundOutcome::NoChange,
        }))
    })
    .await?;

    Ok(laravel::http::Json(payload).into_response())
}

pub async fn sync(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    rack_generator: Inject<dyn RackGenerator>,
) -> laravel::Result<Response> {
    let (room, _) = load_room_and_member(&raw_code, player.id).await?;
    let room_code = room.code.clone();

    let payload = db::transaction(async |_| {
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
            return Ok::<_, laravel::Error>(json!({
                "changed": false,
                "status": game_match.status,
                "phase": state.public.phase,
                "roundNumber": state.public.round_number,
                "serverNowMs": now_ms,
            }));
        }

        let mut state = parse_state(&game_match)?;

        let action = advance_if_due(&mut state, now_ms, &*wordlist, &*rack_generator);
        let changed = action.outcome != RoundOutcome::NoChange;
        if changed {
            let reason = match action.outcome {
                RoundOutcome::Revealed { completed: true } => "completed",
                RoundOutcome::Revealed { completed: false } => "revealed",
                RoundOutcome::NextRoundStarted => "round_started",
                _ => "synced",
            };
            persist_state_and_side_effects(
                &room_code,
                &mut game_match,
                &state,
                action.revealed_round.as_ref(),
                now,
                reason,
            )
            .await?;
        }

        Ok::<_, laravel::Error>(json!({
            "changed": changed,
            "status": game_match.status,
            "phase": state.public.phase,
            "roundNumber": state.public.round_number,
            "serverNowMs": now_ms,
        }))
    })
    .await?;

    Ok(laravel::http::Json(payload).into_response())
}

pub async fn advance_if_due_for_room_view(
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

    let Ok(state) = parse_state(&game_match) else {
        return Ok(Some(game_match));
    };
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
    let updated = db::transaction(async |_| {
        let Some(mut locked_match) = GameMatch::query()
            .filter(GameMatch::id.eq(match_id) & GameMatch::room_id.eq(room.id) & GameMatch::game.eq(GameKind::Wordy))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok::<_, laravel::Error>(None);
        };
        if locked_match.status != MatchStatus::Active {
            return Ok(None);
        }

        let mut locked_state = parse_state(&locked_match)?;
        let now = laravel::now().timestamp();
        let action = advance_if_due(&mut locked_state, now.as_millisecond(), wordlist, rack_generator);
        if action.outcome == RoundOutcome::NoChange {
            return Ok(Some(locked_match));
        }

        let reason = match action.outcome {
            RoundOutcome::Revealed { completed: true } => "completed",
            RoundOutcome::Revealed { completed: false } => "revealed",
            RoundOutcome::NextRoundStarted => "round_started",
            _ => "synced",
        };
        persist_state_and_side_effects(
            &room_code,
            &mut locked_match,
            &locked_state,
            action.revealed_round.as_ref(),
            now,
            reason,
        )
        .await?;

        if locked_match.status == MatchStatus::Active {
            Ok(Some(locked_match))
        } else {
            Ok(None)
        }
    })
    .await?;

    Ok(updated)
}

pub async fn handle_forfeit_in_tx(
    room_code: &str,
    game_match: &mut GameMatch,
    forfeited_player_id: u64,
    wordlist: &dyn Wordlist,
    rack_generator: &dyn RackGenerator,
) -> laravel::Result<()> {
    let mut state = parse_state(game_match)?;
    let now = laravel::now().timestamp();
    let action = apply_forfeit(
        &mut state,
        forfeited_player_id,
        now.as_millisecond(),
        wordlist,
        rack_generator,
    );
    if action.outcome == RoundOutcome::NoChange {
        return Ok(());
    }

    let reason = match action.outcome {
        RoundOutcome::Forfeited { completed: true } => "completed",
        _ => "seat_forfeited",
    };

    persist_state_and_side_effects(
        room_code,
        game_match,
        &state,
        action.revealed_round.as_ref(),
        now,
        reason,
    )
    .await
}

async fn persist_state_and_side_effects(
    room_code: &str,
    game_match: &mut GameMatch,
    state: &WordyMatchState,
    revealed_round: Option<&RoundResult>,
    now: laravel::time::Timestamp,
    reason: &str,
) -> laravel::Result<()> {
    if let Some(round) = revealed_round {
        persist_round_submissions(game_match.id, round).await?;
    }

    let serialized = serde_json::to_value(state)?;
    let is_completed = state.public.phase == WordyPhase::Completed;

    if is_completed {
        update!(game_match {
            state: serialized,
            status: MatchStatus::Completed,
            winner_player_id: state.public.winner_player_id,
            current_seat_id: None::<u64>,
            ended_at: Some(now),
        })
        .await?;

        let seats = Seat::query().filter(Seat::match_id.eq(game_match.id)).get().await?;
        for mut seat in seats {
            if let Some(entry) = state.public.standings.iter().find(|e| e.player_id == seat.player_id) {
                update!(seat {
                    placement: Some(entry.placement),
                    outcome: Some(entry.outcome.clone()),
                })
                .await?;
            }
        }

        MatchUpdated {
            code: room_code.to_string(),
            match_id: game_match.id,
            status: "completed".into(),
            reason: "completed".into(),
        }
        .dispatch()
        .await?;
    } else {
        update!(game_match { state: serialized }).await?;
    }

    let phase = match state.public.phase {
        WordyPhase::Playing => "playing",
        WordyPhase::BetweenRounds => "between_rounds",
        WordyPhase::Completed => "completed",
    };

    WordyUpdated {
        code: room_code.to_string(),
        match_id: game_match.id,
        phase: phase.into(),
        round_number: state.public.round_number,
        reason: reason.into(),
    }
    .dispatch()
    .await?;

    Ok(())
}

async fn persist_round_submissions(match_id: u64, round: &RoundResult) -> laravel::Result<()> {
    for result in &round.results {
        if result.word.is_empty() {
            continue;
        }
        create!(WordySubmission {
            match_id,
            player_id: result.player_id,
            round_number: round.round_number as i32,
            word: &result.word,
            length: result.length as i32,
            is_valid: result.is_valid,
            is_winner: result.is_winner,
        })
        .await?;
    }
    Ok(())
}

async fn load_room_and_member(
    raw_code: &str,
    player_id: u64,
) -> laravel::Result<(Room, crate::models::RoomMembership)> {
    let Some(room) = Room::find_open_by_code(raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };
    let Some(membership) = room.membership_for(player_id).await? else {
        laravel::abort!(403, "You are not a member of this room.");
    };
    Ok((room, membership))
}

async fn load_active_wordy_match_for_update(room_id: u64, match_id: u64) -> laravel::Result<GameMatch> {
    let Some(game_match) = GameMatch::query()
        .filter(
            GameMatch::id.eq(match_id)
                & GameMatch::room_id.eq(room_id)
                & GameMatch::game.eq(GameKind::Wordy)
                & GameMatch::status.eq(MatchStatus::Active),
        )
        .lock_for_update()
        .first()
        .await?
    else {
        laravel::abort!(404, "Active Wordy match not found in this room.");
    };
    Ok(game_match)
}

async fn load_active_seat_or_forbidden(match_id: u64, player_id: u64) -> laravel::Result<Seat> {
    let Some(seat) = Seat::query()
        .filter(Seat::match_id.eq(match_id) & Seat::player_id.eq(player_id) & Seat::status.eq(SeatStatus::Active))
        .first()
        .await?
    else {
        laravel::abort!(403, "Only active seated players can perform this action.");
    };
    Ok(seat)
}
