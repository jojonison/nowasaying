use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

#[model]
#[derive(Authenticatable)]
pub struct Player {
    pub id: u64,
    #[auth(username)]
    pub username: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlayerSummary {
    pub id: u64,
    pub username: String,
}

impl From<&Player> for PlayerSummary {
    fn from(player: &Player) -> Self {
        Self {
            id: player.id,
            username: player.username.clone(),
        }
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
}
