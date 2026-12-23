use std::sync::Arc;

use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::services::WordyConfig;
use crate::games::cards::{DeckShuffler, RandomDeckShuffler};
use crate::games::wordy::{DefaultRackGenerator, RackGenerator, Wordlist, WordlistService};
use crate::http::middleware::{HandleInertiaRequests, ensure_not_banned::ensure_not_banned};
use crate::models::Player;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance_as(Arc::new(RandomDeckShuffler) as Arc<dyn DeckShuffler>);
            app.singleton_as(async |app| {
                let dir = app.config().section::<WordyConfig>().wordlists_dir.clone();
                let service = WordlistService::load_from_dir(dir)?;
                Ok(Arc::new(service) as Arc<dyn Wordlist>)
            });
            app.singleton_as(async |_app| Ok(Arc::new(DefaultRackGenerator::new()) as Arc<dyn RackGenerator>));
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
                web.append(inertia::middleware(HandleInertiaRequests));
                web.append(ensure_not_banned);
            });
        })
        .booted(async |app| {
            app.resolve::<dyn Wordlist>().await?;
            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}
