use laravel::foundation::ApplicationBuilder;
use laravel::{Application};

use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .health("/up");
        })
        .booted(|_| async move {
            if let Err(err) = crate::support::migrations::ensure_schema().await {
                tracing::warn!("schema migration warning: {err}");
            }
            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}
