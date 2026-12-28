//! `/healthcheck` (no gates) and `/ping` (version gate, no API key).
//! Agent C owns this file in Phase 1C.

use actix_web::{HttpResponse, get};
use serde_json::json;

/// Liveness probe: 200 `{"status":"ok"}` — no API key, no version gate
/// (Go `health_controller.go`; used by the Docker HEALTHCHECK).
#[get("/healthcheck")]
pub async fn healthcheck() -> HttpResponse {
    HttpResponse::Ok().json(json!({ "status": "ok" }))
}

/// 200 `{"status":"ok","schema_version":"6","timestamp":"<UTC ISO ms>"}`.
/// Timestamp format: `2026-12-27T10:00:00.000Z` (chrono, UTC, millisecond
/// precision, literal `Z`). Version gate runs in middleware.
#[get("/ping")]
pub async fn ping() -> Result<HttpResponse, crate::error::ApiError> {
    todo!("Phase 1C")
}
