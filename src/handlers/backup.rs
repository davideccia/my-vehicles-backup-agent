//! The ten `/backup/{table}` routes (Agent D, Phase 1D).
//! FROZEN signatures in Phase 0.
//!
//! POST flow: read body → `decode_envelope` →
//! `validate_rows(spec)` → `duplicate_id` → `rows_into::<T>` →
//! `Store::sync_*` → 201 `{"upserted_count":N,"deleted_count":M}`.
//! Validation failures → 400; store failures → 500 `internal_error`.
//!
//! GET flow: `Store::fetch_*` → 200 `{"version":"<request version>",
//! "data":[rows]}` (echo the query's version verbatim).
//!
//! API-key + version gates run in middleware, not here.

use std::sync::Arc;

use actix_web::{HttpResponse, web};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::ApiError;
use crate::store::{Store, SyncCounts};
use crate::validation::envelope::{decode_envelope, rows_into};
use crate::validation::specs::{
    TableSpec, VEHICLE_REFUEL_SPEC, VEHICLE_SERVICE_REMINDER_SPEC, VEHICLE_SERVICE_SPEC,
    VEHICLE_SERVICE_TYPE_SPEC, VEHICLE_SPEC, duplicate_id, validate_rows,
};

/// `?version=7` on GET requests (already gated by middleware).
#[derive(Debug, Deserialize)]
pub struct VersionQuery {
    pub version: String,
}

pub async fn post_vehicles(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let rows = rows_from_body(&body, &VEHICLE_SPEC)?;
    let counts = store.sync_vehicles(rows).await?;
    Ok(created_response(counts))
}

pub async fn get_vehicles(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let rows = store.fetch_vehicles().await?;
    Ok(table_response(&query.version, rows))
}

pub async fn post_vehicle_refuels(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let rows = rows_from_body(&body, &VEHICLE_REFUEL_SPEC)?;
    let counts = store.sync_vehicle_refuels(rows).await?;
    Ok(created_response(counts))
}

pub async fn get_vehicle_refuels(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let rows = store.fetch_vehicle_refuels().await?;
    Ok(table_response(&query.version, rows))
}

pub async fn post_vehicle_service_types(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let rows = rows_from_body(&body, &VEHICLE_SERVICE_TYPE_SPEC)?;
    let counts = store.sync_vehicle_service_types(rows).await?;
    Ok(created_response(counts))
}

pub async fn get_vehicle_service_types(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let rows = store.fetch_vehicle_service_types().await?;
    Ok(table_response(&query.version, rows))
}

pub async fn post_vehicle_services(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let rows = rows_from_body(&body, &VEHICLE_SERVICE_SPEC)?;
    let counts = store.sync_vehicle_services(rows).await?;
    Ok(created_response(counts))
}

pub async fn get_vehicle_services(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let rows = store.fetch_vehicle_services().await?;
    Ok(table_response(&query.version, rows))
}

pub async fn post_vehicle_service_reminders(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let rows = rows_from_body(&body, &VEHICLE_SERVICE_REMINDER_SPEC)?;
    let counts = store.sync_vehicle_service_reminders(rows).await?;
    Ok(created_response(counts))
}

pub async fn get_vehicle_service_reminders(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let rows = store.fetch_vehicle_service_reminders().await?;
    Ok(table_response(&query.version, rows))
}

/// Shared POST pipeline: envelope decode → per-row spec
/// checks → duplicate-id → typed conversion. First violation wins (400).
fn rows_from_body<T: DeserializeOwned>(body: &[u8], spec: &TableSpec) -> Result<Vec<T>, ApiError> {
    let env = decode_envelope(body)?;
    validate_rows(&env.data, spec)?;
    // A duplicate *empty* id is not a 400 (missing ids fail the required
    // check; non-string ids fail rows_into). `duplicate_id` yields Some("")
    // for that case, so filter it out.
    if let Some(dup) = duplicate_id(&env.data).filter(|id| !id.is_empty()) {
        return Err(ApiError::BadRequest(format!(
            "duplicate id \"{dup}\" in payload"
        )));
    }
    rows_into(env.data)
}

/// 201 `{"upserted_count":N,"deleted_count":M}` from the store's sync result.
fn created_response(counts: SyncCounts) -> HttpResponse {
    HttpResponse::Created().json(json!({
        "upserted_count": counts.upserted_count,
        "deleted_count": counts.deleted_count,
    }))
}

/// 200 `{"version":"<request version>","data":[rows]}` — the query's version
/// is echoed verbatim, never hardcoded.
fn table_response<T: Serialize>(version: &str, rows: Vec<T>) -> HttpResponse {
    HttpResponse::Ok().json(json!({ "version": version, "data": rows }))
}

/// In-memory `Store` mock shared by the backup and dashboard handler tests
/// (Agent A's SQLite impl is wired in Phase 2). Canned results per table;
/// `fail: true` makes every method return a `StoreError`.
#[cfg(test)]
pub(crate) mod mock {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use crate::models::{
        Vehicle, VehicleRefuel, VehicleService, VehicleServiceReminder, VehicleServiceType,
    };
    use crate::store::{Store, StoreError, SyncCounts};

    /// The five `/dashboard/stats` counters.
    #[derive(Debug, Clone, Copy, Default)]
    pub(crate) struct Counts {
        pub vehicles: i64,
        pub refuels: i64,
        pub services: i64,
        pub service_types: i64,
        pub service_reminders: i64,
    }

    /// Rows captured by the most recent `sync_*` call, so tests can assert
    /// the handler passed the converted rows through unchanged.
    #[derive(Debug)]
    pub(crate) enum Synced {
        Vehicles(Vec<Vehicle>),
        Refuels(Vec<VehicleRefuel>),
        ServiceTypes(Vec<VehicleServiceType>),
        Services(Vec<VehicleService>),
        Reminders(Vec<VehicleServiceReminder>),
    }

    pub(crate) struct MockStore {
        /// When true, every method fails with a `StoreError` (→ 500).
        pub fail: bool,
        /// Canned result returned by every `sync_*` call.
        pub sync_counts: SyncCounts,
        pub vehicles: Vec<Vehicle>,
        pub refuels: Vec<VehicleRefuel>,
        pub service_types: Vec<VehicleServiceType>,
        pub services: Vec<VehicleService>,
        pub reminders: Vec<VehicleServiceReminder>,
        pub counts: Counts,
        pub last_sync: Mutex<Option<Synced>>,
    }

    impl Default for MockStore {
        fn default() -> Self {
            Self {
                fail: false,
                sync_counts: SyncCounts {
                    upserted_count: 0,
                    deleted_count: 0,
                },
                vehicles: Vec::new(),
                refuels: Vec::new(),
                service_types: Vec::new(),
                services: Vec::new(),
                reminders: Vec::new(),
                counts: Counts::default(),
                last_sync: Mutex::new(None),
            }
        }
    }

    impl MockStore {
        pub fn new() -> Self {
            Self::default()
        }

        /// Every store method fails (exercises the 500 `internal_error` path).
        pub fn failing() -> Self {
            Self {
                fail: true,
                ..Self::default()
            }
        }

        fn store_error() -> StoreError {
            StoreError("mock store failure".into())
        }
    }

    #[async_trait]
    impl Store for MockStore {
        async fn sync_vehicles(&self, rows: Vec<Vehicle>) -> Result<SyncCounts, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            *self.last_sync.lock().unwrap() = Some(Synced::Vehicles(rows));
            Ok(self.sync_counts)
        }

        async fn fetch_vehicles(&self) -> Result<Vec<Vehicle>, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.vehicles.clone())
        }

        async fn count_vehicles(&self) -> Result<i64, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.counts.vehicles)
        }

        async fn sync_vehicle_refuels(
            &self,
            rows: Vec<VehicleRefuel>,
        ) -> Result<SyncCounts, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            *self.last_sync.lock().unwrap() = Some(Synced::Refuels(rows));
            Ok(self.sync_counts)
        }

        async fn fetch_vehicle_refuels(&self) -> Result<Vec<VehicleRefuel>, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.refuels.clone())
        }

        async fn count_vehicle_refuels(&self) -> Result<i64, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.counts.refuels)
        }

        async fn sync_vehicle_service_types(
            &self,
            rows: Vec<VehicleServiceType>,
        ) -> Result<SyncCounts, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            *self.last_sync.lock().unwrap() = Some(Synced::ServiceTypes(rows));
            Ok(self.sync_counts)
        }

        async fn fetch_vehicle_service_types(&self) -> Result<Vec<VehicleServiceType>, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.service_types.clone())
        }

        async fn count_vehicle_service_types(&self) -> Result<i64, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.counts.service_types)
        }

        async fn sync_vehicle_services(
            &self,
            rows: Vec<VehicleService>,
        ) -> Result<SyncCounts, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            *self.last_sync.lock().unwrap() = Some(Synced::Services(rows));
            Ok(self.sync_counts)
        }

        async fn fetch_vehicle_services(&self) -> Result<Vec<VehicleService>, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.services.clone())
        }

        async fn count_vehicle_services(&self) -> Result<i64, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.counts.services)
        }

        async fn sync_vehicle_service_reminders(
            &self,
            rows: Vec<VehicleServiceReminder>,
        ) -> Result<SyncCounts, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            *self.last_sync.lock().unwrap() = Some(Synced::Reminders(rows));
            Ok(self.sync_counts)
        }

        async fn fetch_vehicle_service_reminders(
            &self,
        ) -> Result<Vec<VehicleServiceReminder>, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.reminders.clone())
        }

        async fn count_vehicle_service_reminders(&self) -> Result<i64, StoreError> {
            if self.fail {
                return Err(Self::store_error());
            }
            Ok(self.counts.service_reminders)
        }
    }
}

#[cfg(test)]
mod tests {
    use actix_web::http::StatusCode;
    use actix_web::test::{TestRequest, call_service, init_service, read_body_json};
    use actix_web::{App, web};
    use serde_json::{Value, json};

    use super::mock::{MockStore, Synced};
    use super::*;
    use crate::models::{
        FuelType, FuelUnit, IntervalUnit, Vehicle, VehicleRefuel, VehicleService,
        VehicleServiceReminder, VehicleServiceType,
    };

    fn app_data(store: MockStore) -> web::Data<Arc<dyn Store>> {
        let store: Arc<dyn Store> = Arc::new(store);
        web::Data::new(store)
    }

    /// Drive a GET handler through a real actix service (no middleware:
    /// key/version gates are Agent C's scope and tested separately).
    async fn call_get(store: MockStore, route: actix_web::Route, uri: &str) -> (StatusCode, Value) {
        let app = init_service(App::new().app_data(app_data(store)).route("/table", route)).await;
        let req = TestRequest::get().uri(uri).to_request();
        let resp = call_service(&app, req).await;
        let status = resp.status();
        (status, read_body_json(resp).await)
    }

    /// Drive a POST handler with a raw JSON body (the version middleware
    /// already gated the body's version in production).
    async fn call_post(
        store: MockStore,
        route: actix_web::Route,
        body: Vec<u8>,
    ) -> (StatusCode, Value) {
        let app = init_service(App::new().app_data(app_data(store)).route("/table", route)).await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(body)
            .to_request();
        let resp = call_service(&app, req).await;
        let status = resp.status();
        (status, read_body_json(resp).await)
    }

    fn envelope(rows: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({ "version": "7", "data": rows })).unwrap()
    }

    fn vehicle_row(id: &str) -> Value {
        json!({
            "id": id,
            "plate_number": "AB123CD",
            "brand": "Fiat",
            "model": "Panda",
            "year": 2020,
            "fuel_type": "PETROL",
            "fuel_unit": "LITERS",
            "color": "#4CAF50"
        })
    }

    fn refuel_row(id: &str) -> Value {
        json!({
            "id": id,
            "vehicle_id": "v1",
            "date": 19_000,
            "unit_price": 1.85,
            "liters": 40.0,
            "total_price": 74.0
        })
    }

    fn service_type_row(id: &str) -> Value {
        json!({ "id": id, "icon": "wrench", "label": "Oil change" })
    }

    fn service_row(id: &str) -> Value {
        json!({
            "id": id,
            "vehicle_id": "v1",
            "vehicle_service_type_id": "st1",
            "date": 19_100,
            "amount": 120.5
        })
    }

    fn reminder_row(id: &str) -> Value {
        json!({
            "id": id,
            "vehicle_id": "v1",
            "vehicle_service_type_id": "st1",
            "every": 15000,
            "interval_value": 1,
            "interval_unit": "YEARS",
            "created_at": 20816
        })
    }

    fn sample_vehicle(id: &str) -> Vehicle {
        Vehicle {
            id: id.to_owned(),
            plate_number: "AB123CD".to_owned(),
            brand: "Fiat".to_owned(),
            model: "Panda".to_owned(),
            year: 2020,
            fuel_type: FuelType::Petrol,
            fuel_unit: FuelUnit::Liters,
            purchase_date: Some(18_000),
            purchase_odometer: None,
            color: "#4CAF50".to_owned(),
        }
    }

    fn sample_refuel() -> VehicleRefuel {
        VehicleRefuel {
            id: "r1".to_owned(),
            vehicle_id: "v1".to_owned(),
            date: 19_000,
            unit_price: 1.85,
            liters: 40.0,
            total_price: 74.0,
            tank_status: None,
            place: Some("Shell".to_owned()),
            odometer: None,
        }
    }

    fn sample_service_type() -> VehicleServiceType {
        VehicleServiceType {
            id: "st1".to_owned(),
            icon: "wrench".to_owned(),
            label: "Oil change".to_owned(),
        }
    }

    fn sample_service() -> VehicleService {
        VehicleService {
            id: "s1".to_owned(),
            vehicle_id: "v1".to_owned(),
            vehicle_service_type_id: "st1".to_owned(),
            date: 19_100,
            amount: 120.5,
            place: None,
            notes: Some("annual check".to_owned()),
            odometer: None,
        }
    }

    fn sample_reminder() -> VehicleServiceReminder {
        VehicleServiceReminder {
            id: "rem1".to_owned(),
            vehicle_id: "v1".to_owned(),
            vehicle_service_type_id: "st1".to_owned(),
            every: Some(15_000),
            interval_value: Some(1),
            interval_unit: Some(IntervalUnit::Years),
            created_at: Some(20_816),
        }
    }

    // ---- GET handlers (green now: no validation dependency) ----

    #[actix_web::test]
    async fn get_vehicles_returns_200_with_store_rows() {
        let mut store = MockStore::new();
        store.vehicles = vec![sample_vehicle("v1")];
        let (status, body) = call_get(store, web::get().to(get_vehicles), "/table?version=7").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([sample_vehicle("v1")]));
    }

    #[actix_web::test]
    async fn get_vehicles_echoes_query_version_verbatim() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicles),
            "/table?version=0006",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], json!("0006"));
    }

    #[actix_web::test]
    async fn get_vehicles_returns_empty_data_array_when_table_empty() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicles),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([]));
    }

    #[actix_web::test]
    async fn get_vehicles_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_get(
            MockStore::failing(),
            web::get().to(get_vehicles),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn get_vehicle_refuels_returns_200_with_store_rows() {
        let mut store = MockStore::new();
        store.refuels = vec![sample_refuel()];
        let (status, body) = call_get(
            store,
            web::get().to(get_vehicle_refuels),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([sample_refuel()]));
    }

    #[actix_web::test]
    async fn get_vehicle_refuels_echoes_query_version_verbatim() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_refuels),
            "/table?version=0006",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], json!("0006"));
    }

    #[actix_web::test]
    async fn get_vehicle_refuels_returns_empty_data_array_when_table_empty() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_refuels),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([]));
    }

    #[actix_web::test]
    async fn get_vehicle_refuels_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_get(
            MockStore::failing(),
            web::get().to(get_vehicle_refuels),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn get_vehicle_service_types_returns_200_with_store_rows() {
        let mut store = MockStore::new();
        store.service_types = vec![sample_service_type()];
        let (status, body) = call_get(
            store,
            web::get().to(get_vehicle_service_types),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([sample_service_type()]));
    }

    #[actix_web::test]
    async fn get_vehicle_service_types_echoes_query_version_verbatim() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_service_types),
            "/table?version=0006",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], json!("0006"));
    }

    #[actix_web::test]
    async fn get_vehicle_service_types_returns_empty_data_array_when_table_empty() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_service_types),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([]));
    }

    #[actix_web::test]
    async fn get_vehicle_service_types_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_get(
            MockStore::failing(),
            web::get().to(get_vehicle_service_types),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn get_vehicle_services_returns_200_with_store_rows() {
        let mut store = MockStore::new();
        store.services = vec![sample_service()];
        let (status, body) = call_get(
            store,
            web::get().to(get_vehicle_services),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([sample_service()]));
    }

    #[actix_web::test]
    async fn get_vehicle_services_echoes_query_version_verbatim() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_services),
            "/table?version=0006",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], json!("0006"));
    }

    #[actix_web::test]
    async fn get_vehicle_services_returns_empty_data_array_when_table_empty() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_services),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([]));
    }

    #[actix_web::test]
    async fn get_vehicle_services_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_get(
            MockStore::failing(),
            web::get().to(get_vehicle_services),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn get_vehicle_service_reminders_returns_200_with_store_rows() {
        let mut store = MockStore::new();
        store.reminders = vec![sample_reminder()];
        let (status, body) = call_get(
            store,
            web::get().to(get_vehicle_service_reminders),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([sample_reminder()]));
    }

    #[actix_web::test]
    async fn get_vehicle_service_reminders_echoes_query_version_verbatim() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_service_reminders),
            "/table?version=0006",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], json!("0006"));
    }

    #[actix_web::test]
    async fn get_vehicle_service_reminders_returns_empty_data_array_when_table_empty() {
        let (status, body) = call_get(
            MockStore::new(),
            web::get().to(get_vehicle_service_reminders),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!([]));
    }

    #[actix_web::test]
    async fn get_vehicle_service_reminders_maps_store_failure_to_500_internal_error() {
        let (status, body) = call_get(
            MockStore::failing(),
            web::get().to(get_vehicle_service_reminders),
            "/table?version=7",
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal_error" }));
    }

    // ---- POST handlers ----
    // These exercise Agent B's validation pipeline (Phase 1B, now landed)
    // end to end through the handler: decode → validate → duplicate-id →
    // rows_into → store.

    #[actix_web::test]
    async fn post_vehicles_returns_201_with_sync_counts() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 1,
        };
        let body = envelope(vec![vehicle_row("a"), vehicle_row("b")]);
        let (status, resp) = call_post(store, web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 1 }));
    }

    #[actix_web::test]
    async fn post_vehicles_rejects_missing_required_field_with_400() {
        let mut row = vehicle_row("a");
        row.as_object_mut().unwrap().remove("brand");
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicles),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(resp, json!({ "error": "data[0]: \"brand\" is required" }));
    }

    #[actix_web::test]
    async fn post_vehicles_maps_store_failure_to_500_internal_error() {
        let body = envelope(vec![vehicle_row("a")]);
        let (status, resp) =
            call_post(MockStore::failing(), web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(resp, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn post_vehicle_refuels_returns_201_with_sync_counts() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 1,
        };
        let body = envelope(vec![refuel_row("a"), refuel_row("b")]);
        let (status, resp) = call_post(store, web::post().to(post_vehicle_refuels), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 1 }));
    }

    #[actix_web::test]
    async fn post_vehicle_refuels_rejects_missing_required_field_with_400() {
        let mut row = refuel_row("a");
        row.as_object_mut().unwrap().remove("liters");
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicle_refuels),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(resp, json!({ "error": "data[0]: \"liters\" is required" }));
    }

    #[actix_web::test]
    async fn post_vehicle_refuels_maps_store_failure_to_500_internal_error() {
        let body = envelope(vec![refuel_row("a")]);
        let (status, resp) = call_post(
            MockStore::failing(),
            web::post().to(post_vehicle_refuels),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(resp, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn post_vehicle_service_types_returns_201_with_sync_counts() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 1,
        };
        let body = envelope(vec![service_type_row("a"), service_type_row("b")]);
        let (status, resp) =
            call_post(store, web::post().to(post_vehicle_service_types), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 1 }));
    }

    #[actix_web::test]
    async fn post_vehicle_service_types_rejects_missing_required_field_with_400() {
        let mut row = service_type_row("a");
        row.as_object_mut().unwrap().remove("label");
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicle_service_types),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(resp, json!({ "error": "data[0]: \"label\" is required" }));
    }

    #[actix_web::test]
    async fn post_vehicle_service_types_maps_store_failure_to_500_internal_error() {
        let body = envelope(vec![service_type_row("a")]);
        let (status, resp) = call_post(
            MockStore::failing(),
            web::post().to(post_vehicle_service_types),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(resp, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn post_vehicle_services_returns_201_with_sync_counts() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 1,
        };
        let body = envelope(vec![service_row("a"), service_row("b")]);
        let (status, resp) = call_post(store, web::post().to(post_vehicle_services), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 1 }));
    }

    #[actix_web::test]
    async fn post_vehicle_services_rejects_missing_required_field_with_400() {
        let mut row = service_row("a");
        row.as_object_mut().unwrap().remove("amount");
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicle_services),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(resp, json!({ "error": "data[0]: \"amount\" is required" }));
    }

    #[actix_web::test]
    async fn post_vehicle_services_maps_store_failure_to_500_internal_error() {
        let body = envelope(vec![service_row("a")]);
        let (status, resp) = call_post(
            MockStore::failing(),
            web::post().to(post_vehicle_services),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(resp, json!({ "error": "internal_error" }));
    }

    #[actix_web::test]
    async fn post_vehicle_service_reminders_returns_201_with_sync_counts() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 1,
        };
        let body = envelope(vec![reminder_row("a"), reminder_row("b")]);
        let (status, resp) =
            call_post(store, web::post().to(post_vehicle_service_reminders), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 1 }));
    }

    #[actix_web::test]
    async fn post_vehicle_service_reminders_rejects_missing_required_field_with_400() {
        let mut row = reminder_row("a");
        row.as_object_mut()
            .unwrap()
            .remove("vehicle_service_type_id");
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicle_service_reminders),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            resp,
            json!({ "error": "data[0]: \"vehicle_service_type_id\" is required" })
        );
    }

    #[actix_web::test]
    async fn post_vehicle_service_reminders_rejects_missing_cadence_with_400() {
        let mut row = reminder_row("a");
        let fields = row.as_object_mut().unwrap();
        for key in ["every", "interval_value", "interval_unit"] {
            fields.remove(key);
        }
        let (status, resp) = call_post(
            MockStore::new(),
            web::post().to(post_vehicle_service_reminders),
            envelope(vec![row]),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            resp,
            json!({ "error": "data[0]: \"every\" or \"interval_value\"/\"interval_unit\" is required" })
        );
    }

    #[actix_web::test]
    async fn post_vehicle_service_reminders_maps_store_failure_to_500_internal_error() {
        let body = envelope(vec![reminder_row("a")]);
        let (status, resp) = call_post(
            MockStore::failing(),
            web::post().to(post_vehicle_service_reminders),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(resp, json!({ "error": "internal_error" }));
    }

    // ---- POST pipeline corner cases (contract parity, vehicles table) ----

    #[actix_web::test]
    async fn post_vehicles_passes_converted_rows_to_store() {
        // Keep an Arc handle on the mock so the captured rows stay
        // inspectable after the service consumed its `web::Data` clone.
        let mock = Arc::new(MockStore::new());
        let store: Arc<dyn Store> = mock.clone();
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/table", web::post().to(post_vehicles)),
        )
        .await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(envelope(vec![vehicle_row("a")]))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED);

        // Optional fields omitted on input must arrive as None.
        let expected = Vehicle {
            purchase_date: None,
            purchase_odometer: None,
            ..sample_vehicle("a")
        };
        let synced = mock.last_sync.lock().unwrap();
        match synced.as_ref() {
            Some(Synced::Vehicles(rows)) => assert_eq!(rows, &vec![expected]),
            other => panic!("expected Synced::Vehicles, got {other:?}"),
        }
    }

    #[actix_web::test]
    async fn post_vehicle_refuels_passes_converted_rows_to_store() {
        let mock = Arc::new(MockStore::new());
        let store: Arc<dyn Store> = mock.clone();
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/table", web::post().to(post_vehicle_refuels)),
        )
        .await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(envelope(vec![refuel_row("a")]))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED);

        let expected = VehicleRefuel {
            id: "a".to_owned(),
            tank_status: None,
            place: None,
            odometer: None,
            ..sample_refuel()
        };
        let synced = mock.last_sync.lock().unwrap();
        match synced.as_ref() {
            Some(Synced::Refuels(rows)) => assert_eq!(rows, &vec![expected]),
            other => panic!("expected Synced::Refuels, got {other:?}"),
        }
    }

    #[actix_web::test]
    async fn post_vehicle_service_types_passes_converted_rows_to_store() {
        let mock = Arc::new(MockStore::new());
        let store: Arc<dyn Store> = mock.clone();
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/table", web::post().to(post_vehicle_service_types)),
        )
        .await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(envelope(vec![service_type_row("a")]))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED);

        let expected = VehicleServiceType {
            id: "a".to_owned(),
            ..sample_service_type()
        };
        let synced = mock.last_sync.lock().unwrap();
        match synced.as_ref() {
            Some(Synced::ServiceTypes(rows)) => assert_eq!(rows, &vec![expected]),
            other => panic!("expected Synced::ServiceTypes, got {other:?}"),
        }
    }

    #[actix_web::test]
    async fn post_vehicle_services_passes_converted_rows_to_store() {
        let mock = Arc::new(MockStore::new());
        let store: Arc<dyn Store> = mock.clone();
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/table", web::post().to(post_vehicle_services)),
        )
        .await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(envelope(vec![service_row("a")]))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED);

        let expected = VehicleService {
            id: "a".to_owned(),
            place: None,
            notes: None,
            odometer: None,
            ..sample_service()
        };
        let synced = mock.last_sync.lock().unwrap();
        match synced.as_ref() {
            Some(Synced::Services(rows)) => assert_eq!(rows, &vec![expected]),
            other => panic!("expected Synced::Services, got {other:?}"),
        }
    }

    #[actix_web::test]
    async fn post_vehicle_service_reminders_passes_converted_rows_to_store() {
        let mock = Arc::new(MockStore::new());
        let store: Arc<dyn Store> = mock.clone();
        let app = init_service(
            App::new()
                .app_data(web::Data::new(store))
                .route("/table", web::post().to(post_vehicle_service_reminders)),
        )
        .await;
        let req = TestRequest::post()
            .uri("/table")
            .set_payload(envelope(vec![reminder_row("a")]))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED);

        let expected = VehicleServiceReminder {
            id: "a".to_owned(),
            ..sample_reminder()
        };
        let synced = mock.last_sync.lock().unwrap();
        match synced.as_ref() {
            Some(Synced::Reminders(rows)) => assert_eq!(rows, &vec![expected]),
            other => panic!("expected Synced::Reminders, got {other:?}"),
        }
    }

    #[actix_web::test]
    async fn post_vehicles_rejects_duplicate_id_with_400() {
        let body = envelope(vec![vehicle_row("a"), vehicle_row("a")]);
        let (status, resp) = call_post(MockStore::new(), web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(resp, json!({ "error": "duplicate id \"a\" in payload" }));
    }

    #[actix_web::test]
    async fn post_vehicles_does_not_reject_duplicate_empty_id() {
        // A duplicate *empty* id is not a 400.
        // Empty strings pass the required check, so both rows reach the
        // store and the sync succeeds with 201.
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 2,
            deleted_count: 0,
        };
        let body = envelope(vec![vehicle_row(""), vehicle_row("")]);
        let (status, resp) = call_post(store, web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 2, "deleted_count": 0 }));
    }

    #[actix_web::test]
    async fn post_vehicles_wipes_table_on_empty_data() {
        let mut store = MockStore::new();
        store.sync_counts = SyncCounts {
            upserted_count: 0,
            deleted_count: 3,
        };
        let body = envelope(vec![]);
        let (status, resp) = call_post(store, web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(resp, json!({ "upserted_count": 0, "deleted_count": 3 }));
    }

    #[actix_web::test]
    async fn post_vehicles_rejects_unknown_envelope_key_with_400() {
        let body = serde_json::to_vec(&json!({
            "version": "7",
            "data": [],
            "extra": 1
        }))
        .unwrap();
        let (status, resp) = call_post(MockStore::new(), web::post().to(post_vehicles), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let error = resp["error"].as_str().unwrap();
        assert!(error.starts_with("invalid request body:"));
    }
}
