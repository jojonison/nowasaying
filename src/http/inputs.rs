use laravel::validation::Sometimes;

use crate::actions::rooms::{PusoyDosSettingsPatch, RoomSettingsPatch, TongitsSettingsPatch, WordySettingsPatch};
use crate::games::cards::{Card, Rank, Suit};
use crate::models::{EndMode, FlushTiebreak, GameKind, StraightOrder};

#[laravel::input]
pub struct CardInput {
    #[validate(required, one_of(["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"]))]
    pub rank: String,
    #[validate(required, one_of(["C", "S", "H", "D"]))]
    pub suit: String,
}

impl CardInput {
    pub fn to_card(&self) -> laravel::Result<Card> {
        let rank = Rank::parse_code(&self.rank).ok_or_else(|| laravel::Error::msg("Invalid rank."))?;
        let suit = Suit::parse_code(&self.suit).ok_or_else(|| laravel::Error::msg("Invalid suit."))?;
        Ok(Card::new(rank, suit))
    }
}

pub fn parse_cards(inputs: &[CardInput]) -> laravel::Result<Vec<Card>> {
    inputs.iter().map(CardInput::to_card).collect()
}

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
    pub flush_tiebreak: Sometimes<FlushTiebreak>,
    pub straight_order: Sometimes<StraightOrder>,
    pub bombs_enabled: Sometimes<bool>,
    pub end_mode: Sometimes<EndMode>,
}

#[laravel::input]
pub struct TongitsSettingsInput {
    pub jackpot_mode: Sometimes<bool>,
}

impl UpdateRoomSettings {
    pub fn into_patch(self) -> RoomSettingsPatch {
        let selected_game = self.selected_game.present().copied();
        let (wordy, pusoy_dos, tongits) = match self.settings.present() {
            Some(input) => (
                input.wordy.present().map(|w| WordySettingsPatch {
                    rack_size: w.rack_size.present().copied(),
                    round_seconds: w.round_seconds.present().copied(),
                    target_wins: w.target_wins.present().copied(),
                }),
                input.pusoy_dos.present().map(|p| PusoyDosSettingsPatch {
                    flush_tiebreak: p.flush_tiebreak.present().copied(),
                    straight_order: p.straight_order.present().copied(),
                    bombs_enabled: p.bombs_enabled.present().copied(),
                    end_mode: p.end_mode.present().copied(),
                }),
                input.tongits.present().map(|t| TongitsSettingsPatch {
                    jackpot_mode: t.jackpot_mode.present().copied(),
                }),
            ),
            None => (None, None, None),
        };

        RoomSettingsPatch {
            selected_game,
            wordy,
            pusoy_dos,
            tongits,
        }
    }
}
