//! `GET /dashboard/stats` (Agent D, Phase 1D). FROZEN signature in Phase 0.
//!
//! 200 `{"data":{"vehicles":n,"refuels":n,"services":n,"service_types":n,
//! "service_reminders":n}}` — five `count_*` calls; any store failure →
//! 500 `internal_error`.

use std::sync::Arc;

use actix_web::{HttpResponse, web};
use serde_json::json;

use crate::error::ApiError;
use crate::store::Store;

pub async fn stats(store: web::Data<Arc<dyn Store>>) -> Result<HttpResponse, ApiError> {
    // Count order mirrors the Go dashboard controller; the short wire keys
    // (`refuels`, `services`) are part of the frozen contract.
    let vehicles = store.count_vehicles().await?;
    let refuels = store.count_vehicle_refuels().await?;
    let services = store.count_vehicle_services().await?;
    let service_types = store.count_vehicle_service_types().await?;
    let service_reminders = store.count_vehicle_service_reminders().await?;

    Ok(HttpResponse::Ok().json(json!({
        "data": {
            "vehicles": vehicles,
            "refuels": refuels,
            "services": services,
            "service_types": service_types,
            "service_reminders": service_reminders,
        }
    })))
}

#[cfg(test)]
mod tests {
    use actix_web::http::StatusCode;
    use actix_web::test::{TestRequest, call_service, init_service, read_body_json};
    use actix_web::{App, web};
    use serde_json::{Value, json};

    use super::*;
    // The mock lives in backup.rs (both handler files are Agent D's); it
    // implements all 15 Store methods with canned results/failures.
    use crate::handlers::backup::mock::{Counts, MockStore};

    async fn call_stats(store: MockStore) -> (StatusCode, Value) {
        let store: Arc<dyn Store> = Arc::new(store);
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/dashboard/stats", web::get().to(stats)),
        )
        .await;
        let req = TestRequest::get()
            .uri("/dashboard/stats?version=6")
            .to_request();
        let resp = call_service(&app, req).await;
        let status = resp.status();
        (status, read_body_json(resp).await)
    }

    #[actix_web::test]
    async fn stats_returns_200_with_five_counts_under_data() {
        let mut store = MockStore::new();
        store.counts = Counts {
            vehicles: 2,
            refuels: 17,
            services: 4,
            service_types: 6,
            service_reminders: 3,
        };
        let (status, body) = call_stats(store).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "data": {
                    "vehicles": 2,
                    "refuels": 17,
                    "services": 4,
                    "service_types": 6,
                    "service_reminders": 3
                }
            })
        );
    }

    #[actix_web::test]
    async fn stats_returns_zero_counts_for_empty_tables() {
        let (status, body) = call_stats(MockStore::new()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "data": {
                    "vehicles": 0,
                    "refuels": 0,
                    "services": 0,
                    "service_types": 0,
                    "service_reminders": 0
                }
            })
        );
    }

    #[actix_web::test]
    async fn stats_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_stats(MockStore::failing()).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }
}
