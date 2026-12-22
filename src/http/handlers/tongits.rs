use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::matches::{self, TongitsTurnAction};
use crate::games::cards::DeckShuffler;
use crate::http::handlers::rooms;
use crate::http::inputs::{CardInput, parse_cards};
use crate::models::Player;

#[laravel::input]
#[validate(authenticated)]
pub struct PickupDiscardInput {
    #[validate(min_items(2), max_items(12))]
    pub hand_cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExposeMeldInput {
    #[validate(min_items(3), max_items(13))]
    pub cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SapawInput {
    #[validate(required, max_length(32))]
    pub meld_id: String,
    #[validate(min_items(1), max_items(12))]
    pub cards: Vec<CardInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DiscardInput {
    pub card: CardInput,
}

#[laravel::input]
#[validate(authenticated)]
pub struct FightResponseInput {
    #[validate(required, one_of(["challenge", "fold"]))]
    pub decision: String,
}

pub async fn draw_stock(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room_code = matches::tongits_turn_action(&raw_code, match_id, player.id, TongitsTurnAction::DrawStock).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn pickup_discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<PickupDiscardInput>,
) -> laravel::Result<Redirect> {
    let hand_cards = parse_cards(&form.hand_cards)?;
    let room_code = matches::tongits_turn_action(
        &raw_code,
        match_id,
        player.id,
        TongitsTurnAction::PickupDiscard { hand_cards },
    )
    .await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn meld(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<ExposeMeldInput>,
) -> laravel::Result<Redirect> {
    let cards = parse_cards(&form.cards)?;
    let room_code =
        matches::tongits_turn_action(&raw_code, match_id, player.id, TongitsTurnAction::ExposeMeld { cards }).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn sapaw(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<SapawInput>,
) -> laravel::Result<Redirect> {
    let cards = parse_cards(&form.cards)?;
    let room_code = matches::tongits_turn_action(
        &raw_code,
        match_id,
        player.id,
        TongitsTurnAction::Sapaw {
            meld_id: form.meld_id,
            cards,
        },
    )
    .await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn discard(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<DiscardInput>,
) -> laravel::Result<Redirect> {
    let card = form.card.to_card()?;
    let room_code =
        matches::tongits_turn_action(&raw_code, match_id, player.id, TongitsTurnAction::Discard { card }).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn fight(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
) -> laravel::Result<Redirect> {
    let room_code = matches::tongits_turn_action(&raw_code, match_id, player.id, TongitsTurnAction::CallFight).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn fight_response(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    Valid(form): Valid<FightResponseInput>,
) -> laravel::Result<Redirect> {
    let room_code = matches::tongits_fight_response(&raw_code, match_id, player.id, &form.decision).await?;

    Ok(redirect!(rooms::show, room_code))
}

pub async fn next_hand(
    Params((raw_code, match_id)): Params<(String, u64)>,
    player: Authenticated<Player>,
    shuffler: Inject<dyn DeckShuffler>,
) -> laravel::Result<Redirect> {
    let room_code = matches::tongits_next_hand(&raw_code, match_id, player.id, &*shuffler).await?;

    Ok(redirect!(rooms::show, room_code))
}
