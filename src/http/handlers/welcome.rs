use laravel::inertia::{self, Page, props};

#[laravel::auth::page(home)]
pub async fn show() -> Page {
    inertia::render("Welcome", props! { laravelVersion => laravel::VERSION })
}
