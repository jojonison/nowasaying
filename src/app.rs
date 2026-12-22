use std::sync::Arc;

use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::games::cards::{DeckShuffler, RandomDeckShuffler};
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::Player;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance_as(Arc::new(RandomDeckShuffler) as Arc<dyn DeckShuffler>);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<Player>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
