use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{
    admin_player_bans, admin_players, players, pusoy_dos, registrations, room_matches, room_memberships, room_messages,
    room_settings, rooms, seat_overrides, sessions, stats, tongits, welcome, wordy,
};
use crate::http::middleware::ensure_admin::ensure_admin;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);

        route.get("/stats", stats::index);
        route.get("/players/{player}", players::show);

        route.post("/rooms", rooms::store);
        route.post("/rooms/join", room_memberships::store);
        route.get("/rooms/{code}", rooms::show);
        route.delete("/rooms/{code}/membership", room_memberships::destroy);
        route.patch("/rooms/{code}/settings", room_settings::update);
        route.get("/rooms/{code}/messages", room_messages::index);
        route.post("/rooms/{code}/messages", room_messages::store);
        route.post("/rooms/{code}/matches", room_matches::store);
        route.post("/rooms/{code}/matches/{match}/abort", room_matches::abort);
        route.post("/rooms/{code}/matches/{match}/pusoy-dos/play", pusoy_dos::play);
        route.post("/rooms/{code}/matches/{match}/pusoy-dos/pass", pusoy_dos::pass);
        route.post("/rooms/{code}/matches/{match}/tongits/draw-stock", tongits::draw_stock);
        route.post(
            "/rooms/{code}/matches/{match}/tongits/pickup-discard",
            tongits::pickup_discard,
        );
        route.post("/rooms/{code}/matches/{match}/tongits/meld", tongits::meld);
        route.post("/rooms/{code}/matches/{match}/tongits/sapaw", tongits::sapaw);
        route.post("/rooms/{code}/matches/{match}/tongits/discard", tongits::discard);
        route.post("/rooms/{code}/matches/{match}/tongits/fight", tongits::fight);
        route.post(
            "/rooms/{code}/matches/{match}/tongits/fight-response",
            tongits::fight_response,
        );
        route.post("/rooms/{code}/matches/{match}/tongits/next-hand", tongits::next_hand);
        route.post("/rooms/{code}/matches/{match}/wordy/submission", wordy::submit);
        route.post("/rooms/{code}/matches/{match}/wordy/ready", wordy::ready);
        route.post("/rooms/{code}/matches/{match}/wordy/sync", wordy::sync);
        route.post("/rooms/{code}/seats/{seat}/skip", seat_overrides::skip);
        route.post("/rooms/{code}/seats/{seat}/forfeit", seat_overrides::forfeit);

        route.prefix("/admin").middleware(ensure_admin).group(|route| {
            route.get("/players", admin_players::index);
            route.get("/players/create", admin_players::create);
            route.post("/players", admin_players::store);
            route.get("/players/{player}/edit", admin_players::edit);
            route.patch("/players/{player}", admin_players::update);
            route.post("/players/{player}/ban", admin_player_bans::store);
            route.delete("/players/{player}/ban", admin_player_bans::destroy);
        });
    });

    route.fallback(async || laravel::abort(404));
}
