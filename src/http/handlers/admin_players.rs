use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::actions;
use crate::models::{Player, PlayerPolicy, PlayerRole};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AdminRoleFilter {
    #[default]
    All,
    Player,
    Admin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AdminStatusFilter {
    #[default]
    All,
    Active,
    Banned,
}

#[laravel::query]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPlayerFilters {
    pub search: Option<String>,
    #[default]
    pub role: AdminRoleFilter,
    #[default]
    pub status: AdminStatusFilter,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPlayerRow {
    pub id: u64,
    pub username: String,
    pub role: PlayerRole,
    pub role_label: &'static str,
    pub is_banned: bool,
    pub banned_at: Option<String>,
    pub ban_reason: Option<String>,
    pub created_at: String,
    pub is_self: bool,
    pub can_ban: bool,
    pub can_demote: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPlayersSummary {
    pub total_count: u64,
    pub admin_count: u64,
    pub banned_count: u64,
}

#[laravel::input]
#[validate(authorize(PlayerPolicy::create))]
pub struct StoreAdminPlayer {
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(24), ascii, alpha_dash, unique(Player::username))]
    pub username: String,
    #[validate(required, password)]
    pub password: Password,
    pub role: PlayerRole,
}

#[laravel::input]
#[validate(authorize(PlayerPolicy::update, route))]
pub struct UpdateAdminPlayer {
    #[transform(lowercase)]
    #[validate(
        required,
        min_length(3),
        max_length(24),
        ascii,
        alpha_dash,
        unique(Player::username, ignore = route("player"))
    )]
    pub username: String,
    pub role: PlayerRole,
    #[validate(password)]
    pub password: Option<Password>,
}

pub async fn index(
    Authenticated(actor): Authenticated<Player>,
    Query(filters): Query<AdminPlayerFilters>,
) -> laravel::Result<Page> {
    actor.authorize(PlayerPolicy::view_any, ()).await?;

    let mut query = Player::query();

    if let Some(search) = filters.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        query = query.filter(Player::username.contains(search.to_lowercase()));
    }

    match filters.role {
        AdminRoleFilter::All => {}
        AdminRoleFilter::Player => query = query.filter(Player::role.eq(PlayerRole::Player)),
        AdminRoleFilter::Admin => query = query.filter(Player::role.eq(PlayerRole::Admin)),
    }

    match filters.status {
        AdminStatusFilter::All => {}
        AdminStatusFilter::Active => query = query.filter(Player::banned_at.is_null()),
        AdminStatusFilter::Banned => query = query.filter(Player::banned_at.is_not_null()),
    }

    let total_count = Player::query().count().await?;
    let admin_count = Player::query()
        .filter(Player::role.eq(PlayerRole::Admin))
        .count()
        .await?;
    let banned_count = Player::query().filter(Player::banned_at.is_not_null()).count().await?;
    let active_admin_count = actions::players::active_admin_count().await?;

    let players = query
        .order_by(Player::created_at.desc())
        .order_by(Player::id.desc())
        .paginate(20)
        .await?
        .with_query_string()
        .map(|p| build_row(&actor, &p, active_admin_count));

    Ok(inertia::render(
        "Admin/Players/Index",
        props! {
            filters => filters,
            summary => AdminPlayersSummary {
                total_count,
                admin_count,
                banned_count,
            },
            players => players,
        },
    ))
}

pub async fn create(Authenticated(actor): Authenticated<Player>) -> laravel::Result<Page> {
    actor.authorize(PlayerPolicy::create, ()).await?;

    Ok(inertia::render("Admin/Players/Create", props! {}))
}

pub async fn store(Valid(form): Valid<StoreAdminPlayer>) -> laravel::Result<Redirect> {
    create!(Player {
        username: &form.username,
        password: &form.password,
        role: form.role,
    })
    .await?;

    Ok(redirect!(index).with("status", "Player created."))
}

pub async fn edit(Authenticated(actor): Authenticated<Player>, player: Player) -> laravel::Result<Page> {
    actor.authorize(PlayerPolicy::update, &player).await?;

    let active_admin_count = actions::players::active_admin_count().await?;
    let target = build_row(&actor, &player, active_admin_count);

    Ok(inertia::render(
        "Admin/Players/Edit",
        props! {
            target => target,
        },
    ))
}

pub async fn update(
    Authenticated(actor): Authenticated<Player>,
    auth: Auth<Player>,
    player: Player,
    Valid(form): Valid<UpdateAdminPlayer>,
) -> laravel::Result<Redirect> {
    let is_self = actor.id == player.id;
    let self_password = if is_self { form.password.clone() } else { None };
    let target_password = if is_self { None } else { form.password };

    actions::players::update_as_admin(&actor, player, form.username, form.role, target_password).await?;

    if let Some(password) = self_password {
        auth.update_password(&password).await?;
    }

    Ok(redirect!(index).with("status", "Player updated."))
}

fn build_row(actor: &Player, target: &Player, active_admin_count: u64) -> AdminPlayerRow {
    let is_self = actor.id == target.id;
    let is_last_active_admin = target.is_active_admin() && active_admin_count <= 1;

    AdminPlayerRow {
        id: target.id,
        username: target.username.clone(),
        role: target.role,
        role_label: target.role.label(),
        is_banned: target.is_banned(),
        banned_at: target.banned_at.map(|ts| ts.to_string()),
        ban_reason: target.ban_reason.clone(),
        created_at: target.created_at.to_string(),
        is_self,
        can_ban: !is_self && !target.is_banned() && !is_last_active_admin,
        can_demote: !is_self && !is_last_active_admin,
    }
}
