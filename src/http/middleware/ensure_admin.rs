use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};

use crate::models::Player;

#[middleware]
pub async fn ensure_admin(auth: Auth<Player>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.user().await?.is_none_or(|player| !player.is_active_admin()) {
        laravel::abort!(403, "Only admins can access this area.");
    }

    Ok(next.run(request).await)
}
