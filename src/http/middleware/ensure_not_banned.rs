use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::models::Player;

#[middleware]
pub async fn ensure_not_banned(
    auth: Auth<Player>,
    inertia: Inertia,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(player) = auth.user().await?
        && player.is_banned()
    {
        let notice = player.ban_notice();
        let expects_json = request.expects_json();
        auth.logout().await?;
        inertia.clear_history();

        if expects_json {
            laravel::abort!(403, "{notice}");
        }

        return Ok(Redirect::to("/login").with("status", notice).into_response());
    }

    Ok(next.run(request).await)
}
