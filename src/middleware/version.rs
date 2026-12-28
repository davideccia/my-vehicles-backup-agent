//! Schema-version gate (Agent C, Phase 1C). FROZEN signature in Phase 0.
//!
//! Use with `actix_web::middleware::from_fn(schema_version)`. Expected
//! value is `config::SCHEMA_VERSION` ("6", hardcoded — never from env).
//!
//! - GET: read `?version=` query param.
//! - POST: peek the body's `version` field ONLY (not the query). Buffer the
//!   payload once, restore it for the handler (`req.set_payload` with the
//!   buffered bytes). Unreadable body → 400 `invalid_body`. Malformed JSON
//!   or non-string `version` → received = "" (the strict decode in the
//!   handler reports malformed bodies later).
//!
//! Mismatch → `ApiError::VersionMismatch { expected, received }` (409).

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;

pub async fn schema_version(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    let _ = (req, next);
    todo!("Phase 1C")
}
