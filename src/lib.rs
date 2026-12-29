//! Library target so production (`main.rs`) and the contract suite
//! (`tests/contract.rs`) build the exact same app: same routes, same
//! middleware scopes, same payload limit.

pub mod config;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod session;
pub mod store;
pub mod validation;

use std::sync::Arc;

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceFactory, ServiceRequest, ServiceResponse};
use actix_web::middleware::from_fn;
use actix_web::{App, Error, web};

use crate::config::Config;
use crate::handlers::{backup, dashboard, dashboard_ui, ping};
use crate::middleware::{allowed_host::allowed_host, api_key::api_key, version::schema_version};
use crate::store::Store;

/// Full route table:
/// - `/healthcheck`: no gates (Docker healthcheck hits it via localhost).
/// - `/ping`: host gate (when `ALLOWED_HOST` is set) + version gate, no API key.
/// - `/dashboard/stats` + `/backup/*`: host gate, then API key, then version
///   gate. The last `.wrap` runs first, so
///   `.wrap(schema_version).wrap(api_key).wrap(allowed_host)` checks the host
///   first, then the key, then the version.
/// - `/dashboard` (GET), `/dashboard/login` (POST), `/dashboard/logout`
///   (POST): host gate only — no API key, no version gate (those are for the
///   machine-to-machine API). Password/session handling lives in the
///   handlers; an empty `DASHBOARD_PASSWORD` makes all three answer 404.
///
/// Callers add `.wrap(Logger::default())` themselves (main.rs and the
/// contract suite both do): Logger changes the response body type, which
/// would leak into this function's return bound.
pub fn configure_app(
    config: web::Data<Config>,
    store: web::Data<Arc<dyn Store>>,
) -> App<
    impl ServiceFactory<
        ServiceRequest,
        Config = (),
        Response = ServiceResponse<BoxBody>,
        Error = Error,
        InitError = (),
    >,
> {
    App::new()
        .app_data(config)
        .app_data(store)
        // No body size limit: actix defaults to 256 KB, which real backups
        // can exceed.
        .app_data(web::PayloadConfig::new(usize::MAX))
        .service(ping::healthcheck)
        .service(
            web::resource("/ping")
                .wrap(from_fn(schema_version))
                .wrap(from_fn(allowed_host))
                .route(web::get().to(ping::ping)),
        )
        .service(
            web::resource("/dashboard/stats")
                .wrap(from_fn(schema_version))
                .wrap(from_fn(api_key))
                .wrap(from_fn(allowed_host))
                .route(web::get().to(dashboard::stats)),
        )
        // MUST stay registered AFTER the `/dashboard/stats` resource above:
        // actix matches in registration order and a scope is a prefix match,
        // so registering this scope first would shadow the frozen JSON API.
        // Host gate only: the version gate is for the machine-to-machine API.
        .service(
            web::scope("/dashboard")
                .wrap(from_fn(allowed_host))
                .service(web::resource("").route(web::get().to(dashboard_ui::index)))
                .service(web::resource("/login").route(web::post().to(dashboard_ui::login)))
                .service(web::resource("/logout").route(web::post().to(dashboard_ui::logout))),
        )
        .service(
            web::scope("/backup")
                .wrap(from_fn(schema_version))
                .wrap(from_fn(api_key))
                .wrap(from_fn(allowed_host))
                .service(
                    web::resource("/vehicles")
                        .route(web::post().to(backup::post_vehicles))
                        .route(web::get().to(backup::get_vehicles)),
                )
                .service(
                    web::resource("/vehicle_refuels")
                        .route(web::post().to(backup::post_vehicle_refuels))
                        .route(web::get().to(backup::get_vehicle_refuels)),
                )
                .service(
                    web::resource("/vehicle_service_types")
                        .route(web::post().to(backup::post_vehicle_service_types))
                        .route(web::get().to(backup::get_vehicle_service_types)),
                )
                .service(
                    web::resource("/vehicle_services")
                        .route(web::post().to(backup::post_vehicle_services))
                        .route(web::get().to(backup::get_vehicle_services)),
                )
                .service(
                    web::resource("/vehicle_service_reminders")
                        .route(web::post().to(backup::post_vehicle_service_reminders))
                        .route(web::get().to(backup::get_vehicle_service_reminders)),
                ),
        )
}
