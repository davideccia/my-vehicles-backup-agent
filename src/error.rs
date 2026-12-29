//! API error type → exact HTTP status + JSON body (wire contract §1.4).
//!
//! FROZEN in Phase 0. The mapping below is the contract; Agent C owns this
//! file in Phase 1 and may refine internals but not the status/body shapes.

use actix_web::{HttpResponse, ResponseError, http::StatusCode};
use serde_json::json;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// 400 `{"error":"<message>"}` — validation failures (unknown field,
    /// required field, enum mismatch, duplicate id, type mismatch).
    #[error("bad request: {0}")]
    BadRequest(String),
    /// 400 `{"error":"invalid_body"}` — request body could not be read.
    #[error("invalid body")]
    InvalidBody,
    /// 401 `{"error":"unauthorized"}` — missing/wrong `x-api-key`, or the
    /// server key is unset (Go parity: unset key rejects everything).
    #[error("unauthorized")]
    Unauthorized,
    /// 403 `{"error":"forbidden"}` — the request's `Host` header does not
    /// match `ALLOWED_HOST` (direct IP:port access when a public URL is
    /// configured).
    #[error("forbidden")]
    Forbidden,
    /// 409 `{"error":"version_mismatch","expected":"6","received":"<x>"}`.
    /// `received` is the empty string when absent/unparseable.
    #[error("version mismatch: expected {expected}, received {received}")]
    VersionMismatch { expected: String, received: String },
    /// 500 `{"error":"internal_error"}` — the real error is logged, never
    /// leaked to the client.
    #[error("internal error: {0}")]
    Internal(#[source] BoxError),
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) | Self::InvalidBody => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::VersionMismatch { .. } => StatusCode::CONFLICT,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        if let Self::Internal(err) = self {
            tracing::error!(error = %err, "internal error");
        }
        let body = match self {
            Self::BadRequest(msg) => json!({ "error": msg }),
            Self::InvalidBody => json!({ "error": "invalid_body" }),
            Self::Unauthorized => json!({ "error": "unauthorized" }),
            Self::Forbidden => json!({ "error": "forbidden" }),
            Self::VersionMismatch { expected, received } => json!({
                "error": "version_mismatch",
                "expected": expected,
                "received": received,
            }),
            Self::Internal(_) => json!({ "error": "internal_error" }),
        };
        HttpResponse::build(self.status_code()).json(body)
    }
}

impl From<crate::store::StoreError> for ApiError {
    fn from(err: crate::store::StoreError) -> Self {
        Self::Internal(Box::new(err))
    }
}
