//! The ten `/backup/{table}` routes (Agent D, Phase 1D).
//! FROZEN signatures in Phase 0.
//!
//! POST flow (Go `postTable`): read body → `decode_envelope` →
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
use serde::Deserialize;

use crate::error::ApiError;
use crate::store::Store;

/// `?version=6` on GET requests (already gated by middleware).
#[derive(Debug, Deserialize)]
pub struct VersionQuery {
    pub version: String,
}

pub async fn post_vehicles(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, body);
    todo!("Phase 1D")
}

pub async fn get_vehicles(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, query);
    todo!("Phase 1D")
}

pub async fn post_vehicle_refuels(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, body);
    todo!("Phase 1D")
}

pub async fn get_vehicle_refuels(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, query);
    todo!("Phase 1D")
}

pub async fn post_vehicle_service_types(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, body);
    todo!("Phase 1D")
}

pub async fn get_vehicle_service_types(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, query);
    todo!("Phase 1D")
}

pub async fn post_vehicle_services(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, body);
    todo!("Phase 1D")
}

pub async fn get_vehicle_services(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, query);
    todo!("Phase 1D")
}

pub async fn post_vehicle_service_reminders(
    store: web::Data<Arc<dyn Store>>,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, body);
    todo!("Phase 1D")
}

pub async fn get_vehicle_service_reminders(
    store: web::Data<Arc<dyn Store>>,
    query: web::Query<VersionQuery>,
) -> Result<HttpResponse, ApiError> {
    let _ = (store, query);
    todo!("Phase 1D")
}
