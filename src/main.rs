use std::sync::Arc;

use actix_web::{HttpServer, middleware::Logger, web};
use my_vehicles_backup_agent::config::Config;
use my_vehicles_backup_agent::configure_app;
use my_vehicles_backup_agent::store::Store;
use my_vehicles_backup_agent::store::sqlite::SqliteStore;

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

    let store = SqliteStore::connect(&config.db_path)
        .await
        .map_err(std::io::Error::other)?;
    let store: Arc<dyn Store> = Arc::new(store);

    // Wrap once outside the closure: per-worker `Data::clone` is an Arc
    // clone, not a deep copy of the config or the pool.
    let config = web::Data::new(config);
    let store = web::Data::new(store);

    HttpServer::new(move || configure_app(config.clone(), store.clone()).wrap(Logger::default()))
        .bind(bind_addr)?
        .run()
        .await
}
