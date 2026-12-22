use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::matches;
use crate::http::handlers::rooms;
use crate::http::inputs::{CardInput, parse_cards};
use crate::models::Player;

#[laravel::input]
#[validate(authenticated)]
pub struct PlayCardsInput {
    #[validate(min_items(1), max_items(5))]
    pub cards: Vec<CardInput>,
}

pub async fn play(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<PlayCardsInput>,
) -> laravel::Result<Redirect> {
    let played_cards = parse_cards(&form.cards)?;
    let room_code = matches::pusoy_dos_play(&raw_code, match_id, player.id, &played_cards).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn pass(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room_code = matches::pusoy_dos_pass(&raw_code, match_id, player.id).await?;

    Ok(redirect!(rooms::show, room_code))
}
