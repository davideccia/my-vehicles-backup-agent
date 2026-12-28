//! `x-api-key` gate (Agent C, Phase 1C). FROZEN signature in Phase 0.
//!
//! Use with `actix_web::middleware::from_fn(api_key)`. Reads the expected
//! key from `req.app_data::<web::Data<Config>>()`. Constant-time compare
//! (`subtle`); unset server key rejects everything protected (Go parity).
//! Failure → `ApiError::Unauthorized` (401 `{"error":"unauthorized"}`).

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;

pub async fn api_key(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    let _ = (req, next);
    todo!("Phase 1C")
}
