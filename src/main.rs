// Phase 0 skeleton: most interfaces are stubs awaiting Phases 1A–1D.
// `expect` (not `allow`) so this becomes a warning once Phase 2 wires the
// stubs up and the suppression is no longer needed — remove it then.
#![expect(dead_code)]

mod config;
mod error;
mod handlers;
mod middleware;
mod models;
mod store;
mod validation;

use actix_web::{App, HttpServer, middleware::Logger};

use crate::config::Config;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::from_env();
    let bind_addr = config.bind_addr();
    tracing::info!(addr = %bind_addr, "starting backup agent");

    // Wrap once outside the closure: per-worker `Data::clone` is an Arc
    // clone, not a deep copy of the config strings.
    let config = actix_web::web::Data::new(config);

    // Phase 2 wires the store pool, migrations, middleware and the full
    // route table; Phase 0 registers only the liveness probe.
    HttpServer::new(move || {
        App::new()
            .wrap(Logger::default())
            .app_data(config.clone())
            .service(handlers::ping::healthcheck)
    })
    .bind(bind_addr)?
    .run()
    .await
}
