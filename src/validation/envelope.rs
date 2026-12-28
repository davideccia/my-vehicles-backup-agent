//! Strict decode of the POST envelope `{"version":"6","data":[...]}`.
//! FROZEN signatures in Phase 0; bodies implemented by Agent B (Phase 1B).
//!
//! Parity notes (Go `requests/envelope.go`):
//! - Only `version` and `data` top-level keys are allowed; anything else →
//!   400 `invalid request body: <detail>`.
//! - `data` omitted or `null` behaves as an empty list (the table is wiped,
//!   201 with `upserted_count: 0`) — Go decodes both to a nil slice.
//! - Unreadable body → `ApiError::InvalidBody` (400 `invalid_body`).

use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// One raw JSON row, as posted by the client.
pub type Row = serde_json::Map<String, serde_json::Value>;

#[derive(Debug, Clone)]
pub struct Envelope {
    pub version: String,
    pub data: Vec<Row>,
}

/// Strict envelope decode (unknown top-level key → 400).
pub fn decode_envelope(body: &[u8]) -> Result<Envelope, ApiError> {
    let _ = body;
    todo!("Phase 1B")
}

/// Convert validated raw rows into the concrete model type, rejecting JSON
/// type mismatches (Go `Remarshal`). Row-level checks must run first.
pub fn rows_into<T: DeserializeOwned>(rows: Vec<Row>) -> Result<Vec<T>, ApiError> {
    let _ = rows;
    todo!("Phase 1B")
}
