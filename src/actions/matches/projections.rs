use serde::Serialize;

use super::{pusoy_dos, tongits, wordy};
use crate::games::cards::Card;
use crate::games::pusoy_dos::{PusoyDosPublicState, StandingEntry};
use crate::games::tongits::{TongitsPhase, TongitsPublicState, TongitsStandingEntry};
use crate::games::wordy::{WordyMySubmission, WordyPublicState, project_my_submission};
use crate::models::{GameKind, GameMatch, MatchStatus, Room, Seat, SeatOutcome, SeatStatus};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatView {
    pub id: u64,
    pub player_id: u64,
    pub username: String,
    pub seat_order: i32,
    pub status: SeatStatus,
    pub placement: Option<i32>,
    pub outcome: Option<SeatOutcome>,
    pub is_current_turn: bool,
    pub is_finished: bool,
    pub can_skip: bool,
    pub can_forfeit: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "game", rename_all = "snake_case")]
pub enum ActiveMatchPayload {
    Wordy {
        state: WordyPublicState,
        #[serde(rename = "mySubmission")]
        my_submission: Option<WordyMySubmission>,
    },
    PusoyDos {
        state: PusoyDosPublicState,
        #[serde(rename = "myHand")]
        my_hand: Option<Vec<Card>>,
    },
    Tongits {
        state: TongitsPublicState,
        #[serde(rename = "myHand")]
        my_hand: Option<Vec<Card>>,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMatchProjection {
    pub id: u64,
    pub game_label: &'static str,
    pub status: MatchStatus,
    pub current_seat_id: Option<u64>,
    pub winner_player_id: Option<u64>,
    pub started_at: String,
    pub seats: Vec<SeatView>,
    #[serde(flatten)]
    pub payload: ActiveMatchPayload,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "game", rename_all = "snake_case")]
pub enum CompletedMatchProjection {
    Wordy {
        #[serde(rename = "matchId")]
        match_id: u64,
        state: WordyPublicState,
        seats: Vec<SeatView>,
    },
    PusoyDos {
        #[serde(rename = "matchId")]
        match_id: u64,
        #[serde(rename = "winnerPlayerId")]
        winner_player_id: Option<u64>,
        seats: Vec<SeatView>,
        standings: Vec<StandingEntry>,
        #[serde(rename = "endedAt")]
        ended_at: Option<String>,
    },
    Tongits {
        #[serde(rename = "matchId")]
        match_id: u64,
        #[serde(rename = "winnerPlayerId")]
        winner_player_id: Option<u64>,
        #[serde(rename = "winnerUsername")]
        winner_username: Option<String>,
        #[serde(rename = "winMethod")]
        win_method: Option<String>,
        #[serde(rename = "winReason")]
        win_reason: Option<String>,
        #[serde(rename = "turnCount")]
        turn_count: u32,
        #[serde(rename = "jackpotMode")]
        jackpot_mode: bool,
        #[serde(rename = "handNumber")]
        hand_number: u32,
        #[serde(rename = "streakCount")]
        streak_count: u32,
        seats: Vec<SeatView>,
        standings: Vec<TongitsStandingEntry>,
        #[serde(rename = "endedAt")]
        ended_at: Option<String>,
    },
}

pub async fn project_active(
    game_match: &GameMatch,
    viewer_player_id: u64,
    is_host: bool,
) -> laravel::Result<ActiveMatchProjection> {
    let seats = game_match.seats_in_order().await?;
    let viewer_seat_id = seats.iter().find(|s| s.player_id == viewer_player_id).map(|s| s.id);

    let (payload, finished_seat_ids, allow_skip): (ActiveMatchPayload, Vec<u64>, bool) = match game_match.game {
        GameKind::Wordy => {
            let state = wordy::parse_state(game_match)?;
            let my_submission = project_my_submission(&state, viewer_player_id);
            (
                ActiveMatchPayload::Wordy {
                    state: state.public,
                    my_submission,
                },
                Vec::new(),
                false,
            )
        }
        GameKind::PusoyDos => {
            let state = pusoy_dos::parse_state(game_match)?;
            let finished = state.public.finished_seat_ids.clone();
            let (public_state, my_hand) = state.project_for(viewer_seat_id);
            (
                ActiveMatchPayload::PusoyDos {
                    state: public_state,
                    my_hand,
                },
                finished,
                true,
            )
        }
        GameKind::Tongits => {
            let state = tongits::parse_state(game_match)?;
            let allow_skip = state.public.phase != TongitsPhase::HandOver;
            let (public_state, my_hand) = state.project_for(viewer_seat_id);
            (
                ActiveMatchPayload::Tongits {
                    state: public_state,
                    my_hand,
                },
                Vec::new(),
                allow_skip,
            )
        }
    };

    let seat_views = seats
        .into_iter()
        .map(|s| {
            let is_finished = finished_seat_ids.contains(&s.id);
            let is_actionable = is_host && s.status == SeatStatus::Active && !is_finished;
            SeatView {
                id: s.id,
                player_id: s.player_id,
                username: s.player.username.clone(),
                seat_order: s.seat_order,
                status: s.status,
                placement: s.placement,
                outcome: s.outcome,
                is_current_turn: game_match.current_seat_id == Some(s.id),
                is_finished,
                can_skip: is_actionable && allow_skip,
                can_forfeit: is_actionable,
            }
        })
        .collect();

    Ok(ActiveMatchProjection {
        id: game_match.id,
        game_label: game_match.game.label(),
        status: game_match.status,
        current_seat_id: game_match.current_seat_id,
        winner_player_id: game_match.winner_player_id,
        started_at: game_match.started_at.to_string(),
        seats: seat_views,
        payload,
    })
}

pub async fn project_last_completed(room: &Room) -> laravel::Result<Option<CompletedMatchProjection>> {
    let Some(latest) = GameMatch::query()
        .filter(GameMatch::room_id.eq(room.id) & GameMatch::status.eq(MatchStatus::Completed))
        .order_by(GameMatch::id.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };

    let seats = latest.seats_in_order().await?;
    let seat_views = completed_seat_views(&seats);

    let projection = match latest.game {
        GameKind::Wordy => {
            let state = wordy::parse_state(&latest)?;
            CompletedMatchProjection::Wordy {
                match_id: latest.id,
                state: state.public,
                seats: seat_views,
            }
        }
        GameKind::PusoyDos => {
            let state = pusoy_dos::parse_state(&latest)?;
            CompletedMatchProjection::PusoyDos {
                match_id: latest.id,
                winner_player_id: latest.winner_player_id,
                seats: seat_views,
                standings: state.public.standings,
                ended_at: latest.ended_at.map(|t| t.to_string()),
            }
        }
        GameKind::Tongits => {
            let state = tongits::parse_state(&latest)?;
            let winner_username = latest.winner_player_id.and_then(|wid| {
                seats
                    .iter()
                    .find(|s| s.player_id == wid)
                    .map(|s| s.player.username.clone())
            });
            CompletedMatchProjection::Tongits {
                match_id: latest.id,
                winner_player_id: latest.winner_player_id,
                winner_username,
                win_method: state.public.win_method,
                win_reason: state.public.win_reason,
                turn_count: state.public.turn_count,
                jackpot_mode: state.public.jackpot_mode,
                hand_number: state.public.hand_number,
                streak_count: state.public.streak_count,
                seats: seat_views,
                standings: state.public.standings,
                ended_at: latest.ended_at.map(|t| t.to_string()),
            }
        }
    };

    Ok(Some(projection))
}

fn completed_seat_views(seats: &[Seat]) -> Vec<SeatView> {
    seats
        .iter()
        .map(|s| SeatView {
            id: s.id,
            player_id: s.player_id,
            username: s.player.username.clone(),
            seat_order: s.seat_order,
            status: s.status,
            placement: s.placement,
            outcome: s.outcome,
            is_current_turn: false,
            is_finished: true,
            can_skip: false,
            can_forfeit: false,
        })
        .collect()
}
