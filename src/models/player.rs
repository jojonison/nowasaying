use laravel::auth::{Access, Authenticatable, RememberToken, policy};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PlayerRole {
    #[default]
    Player,
    Admin,
}

impl PlayerRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Player => "Player",
            Self::Admin => "Admin",
        }
    }
}

#[model]
#[derive(Authenticatable)]
pub struct Player {
    pub id: u64,
    #[auth(username)]
    pub username: String,
    #[default]
    pub role: PlayerRole,
    pub banned_at: Option<Timestamp>,
    pub ban_reason: Option<String>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Player {
    pub fn is_admin(&self) -> bool {
        self.role == PlayerRole::Admin
    }

    pub fn is_banned(&self) -> bool {
        self.banned_at.is_some()
    }

    pub fn is_active_admin(&self) -> bool {
        self.is_admin() && !self.is_banned()
    }

    pub fn ban_notice(&self) -> String {
        match self.ban_reason.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(reason) => format!("This player is banned: {reason}"),
            None => "This player is banned.".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummary {
    pub id: u64,
    pub username: String,
    pub role: PlayerRole,
    pub is_banned: bool,
}

impl From<&Player> for PlayerSummary {
    fn from(player: &Player) -> Self {
        Self {
            id: player.id,
            username: player.username.clone(),
            role: player.role,
            is_banned: player.is_banned(),
        }
    }
}

pub struct PlayerPolicy;

#[policy]
impl PlayerPolicy {
    pub fn view_any(actor: &Player) -> bool {
        actor.is_active_admin()
    }

    pub fn create(actor: &Player) -> bool {
        actor.is_active_admin()
    }

    pub fn update(actor: &Player, _target: &Player) -> bool {
        actor.is_active_admin()
    }

    pub fn ban(actor: &Player, target: &Player) -> Access {
        if !actor.is_active_admin() {
            return Access::deny("Only admins can manage players.");
        }
        if actor.id == target.id {
            return Access::deny("You cannot ban your own account.");
        }
        Access::allow()
    }

    pub fn unban(actor: &Player, _target: &Player) -> bool {
        actor.is_active_admin()
    }
}

#[factory(Player)]
pub struct PlayerFactory;

impl PlayerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Player> {
        create!(Player {
            username: fake.unique().user_name().to_lowercase(),
            password: "password",
        })
    }

    pub fn admin(self) -> Self {
        self.state(|player, _| player.role(PlayerRole::Admin))
    }

    pub fn banned(self) -> Self {
        self.state(|player, _| player.banned_at(Some(laravel::now())))
    }

    pub fn banned_with_reason(self, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        self.state(move |player, _| player.banned_at(Some(laravel::now())).ban_reason(Some(reason.clone())))
    }
}
