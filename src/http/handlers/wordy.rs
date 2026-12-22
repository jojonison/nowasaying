use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::actions::matches;
use crate::games::wordy::{RackGenerator, Wordlist};
use crate::models::Player;

#[laravel::input]
#[validate(authenticated)]
pub struct SubmitWordyWord {
    #[validate(max_length(64))]
    pub word: Option<String>,
    pub lock: Sometimes<bool>,
}

pub async fn submit(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    Valid(form): Valid<SubmitWordyWord>,
) -> laravel::Result<Json<matches::WordySubmitOutcome>> {
    let word = form.word.unwrap_or_default();
    let lock = form.lock.present().copied().unwrap_or(false);
    let outcome = matches::wordy_submit(&raw_code, match_id, player.id, &word, lock, &*wordlist).await?;

    Ok(Json(outcome))
}

pub async fn ready(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    rack_generator: Inject<dyn RackGenerator>,
) -> laravel::Result<Json<matches::WordyReadyOutcome>> {
    let outcome = matches::wordy_ready(&raw_code, match_id, player.id, &*rack_generator).await?;

    Ok(Json(outcome))
}

pub async fn sync(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    wordlist: Inject<dyn Wordlist>,
    rack_generator: Inject<dyn RackGenerator>,
) -> laravel::Result<Json<matches::WordySyncOutcome>> {
    let outcome = matches::wordy_sync(&raw_code, match_id, player.id, &*wordlist, &*rack_generator).await?;

    Ok(Json(outcome))
}
