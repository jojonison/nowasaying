use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::events::RoomUpdated;
use crate::http::handlers::rooms;
use crate::models::{
    GameKind, Player, PusoyDosSettings, Room, RoomPolicy, RoomSettings, TongitsSettings, WordySettings,
};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRoomSettings {
    pub selected_game: Sometimes<GameKind>,
    pub settings: Sometimes<RoomSettingsInput>,
}

#[laravel::input]
pub struct RoomSettingsInput {
    pub wordy: Sometimes<WordySettingsInput>,
    pub pusoy_dos: Sometimes<PusoyDosSettingsInput>,
    pub tongits: Sometimes<TongitsSettingsInput>,
}

#[laravel::input]
pub struct WordySettingsInput {
    #[validate(min_value(7), max_value(26))]
    pub rack_size: Sometimes<u8>,
    #[validate(min_value(5), max_value(120))]
    pub round_seconds: Sometimes<u16>,
    #[validate(min_value(1), max_value(15))]
    pub target_wins: Sometimes<u8>,
}

#[laravel::input]
pub struct PusoyDosSettingsInput {
    #[validate(one_of(["rank_first", "suit_first"]))]
    pub flush_tiebreak: Sometimes<String>,
    #[validate(one_of(["ace_high", "ace_low"]))]
    pub straight_order: Sometimes<String>,
    pub bombs_enabled: Sometimes<bool>,
    #[validate(one_of(["first_out", "play_to_last"]))]
    pub end_mode: Sometimes<String>,
}

#[laravel::input]
pub struct TongitsSettingsInput {
    pub jackpot_mode: Sometimes<bool>,
}

pub async fn update(
    Params(raw_code): Params<String>,
    player: Authenticated<Player>,
    Valid(form): Valid<UpdateRoomSettings>,
) -> laravel::Result<Redirect> {
    let Some(mut room) = Room::find_open_by_code(&raw_code).await? else {
        laravel::abort!(404, "Room not found or closed.");
    };

    player.authorize(RoomPolicy::manage, &room).await?;

    let (selected_game, settings) = apply_settings_update(&room, &form);

    update!(room {
        selected_game,
        settings
    })
    .await?;

    RoomUpdated {
        code: room.code.clone(),
        reason: "settings_updated".into(),
    }
    .dispatch()
    .await?;

    Ok(redirect!(rooms::show, room.code))
}

pub fn apply_settings_update(room: &Room, form: &UpdateRoomSettings) -> (GameKind, RoomSettings) {
    let selected_game = form.selected_game.present().copied().unwrap_or(room.selected_game);
    let mut settings = room.settings.clone();

    if let Some(input) = form.settings.present() {
        apply_wordy(&mut settings.wordy, &input.wordy);
        apply_pusoy_dos(&mut settings.pusoy_dos, &input.pusoy_dos);
        apply_tongits(&mut settings.tongits, &input.tongits);
    }

    (selected_game, settings)
}

fn apply_wordy(target: &mut WordySettings, input: &Sometimes<WordySettingsInput>) {
    let Some(w) = input.present() else {
        return;
    };
    if let Some(&rack_size) = w.rack_size.present() {
        target.rack_size = rack_size;
    }
    if let Some(&round_seconds) = w.round_seconds.present() {
        target.round_seconds = round_seconds;
    }
    if let Some(&target_wins) = w.target_wins.present() {
        target.target_wins = target_wins;
    }
}

fn apply_pusoy_dos(target: &mut PusoyDosSettings, input: &Sometimes<PusoyDosSettingsInput>) {
    let Some(p) = input.present() else {
        return;
    };
    if let Some(v) = p.flush_tiebreak.present() {
        target.flush_tiebreak = v.clone();
    }
    if let Some(v) = p.straight_order.present() {
        target.straight_order = v.clone();
    }
    if let Some(&v) = p.bombs_enabled.present() {
        target.bombs_enabled = v;
    }
    if let Some(v) = p.end_mode.present() {
        target.end_mode = v.clone();
    }
}

fn apply_tongits(target: &mut TongitsSettings, input: &Sometimes<TongitsSettingsInput>) {
    let Some(t) = input.present() else {
        return;
    };
    if let Some(&v) = t.jackpot_mode.present() {
        target.jackpot_mode = v;
    }
}
