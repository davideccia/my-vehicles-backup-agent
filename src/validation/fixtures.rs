//! Shared test fixtures for the Phase 1B validation unit tests.
//!
//! One fully-populated, valid row per table (all required + optional fields),
//! plus small helpers to build envelopes, raw `Row` maps, and to pull the
//! message out of an `ApiError::BadRequest`. Test-only (`#[cfg(test)]`).

use serde_json::{Value, json};

use crate::error::ApiError;
use crate::validation::envelope::Row;

/// Valid `vehicles` row, every field present (optionals populated).
pub fn vehicle() -> Value {
    json!({
        "id": "v-1",
        "plate_number": "AB123CD",
        "brand": "Fiat",
        "model": "Panda",
        "year": 2020,
        "fuel_type": "PETROL",
        "fuel_unit": "LITERS",
        "purchase_date": 18000,
        "purchase_odometer": 15000,
        "color": "#4CAF50"
    })
}

/// Valid `vehicle_refuels` row, every field present (optionals populated).
pub fn refuel() -> Value {
    json!({
        "id": "r-1",
        "vehicle_id": "v-1",
        "date": 19000,
        "unit_price": 1.85,
        "liters": 40.0,
        "total_price": 74.0,
        "tank_status": 50,
        "place": "Shell",
        "odometer": 20000
    })
}

/// Valid `vehicle_service_types` row (no optional fields exist).
pub fn service_type() -> Value {
    json!({
        "id": "st-1",
        "icon": "wrench",
        "label": "Oil change"
    })
}

/// Valid `vehicle_services` row, every field present (optionals populated).
pub fn service() -> Value {
    json!({
        "id": "s-1",
        "vehicle_id": "v-1",
        "vehicle_service_type_id": "st-1",
        "date": 19500,
        "amount": 120.5,
        "place": "Garage",
        "notes": "Annual service",
        "odometer": 25000
    })
}

/// Valid `vehicle_service_reminders` row, every field present (both a km and
/// a time cadence, plus `created_at`).
pub fn reminder() -> Value {
    json!({
        "id": "rm-1",
        "vehicle_id": "v-1",
        "vehicle_service_type_id": "st-1",
        "every": 10000,
        "interval_value": 1,
        "interval_unit": "YEARS",
        "created_at": 20816
    })
}

/// Clone a JSON object into a raw `Row` map.
pub fn row(value: &Value) -> Row {
    value
        .as_object()
        .expect("fixture must be a JSON object")
        .clone()
}

/// Build a `Vec<Row>` from JSON object fixtures.
pub fn rows(values: &[Value]) -> Vec<Row> {
    values.iter().map(row).collect()
}

/// A well-formed envelope `{"version":"7","data":<data>}` as a JSON value.
pub fn envelope(data: Value) -> Value {
    json!({ "version": "7", "data": data })
}

/// Serialize a JSON value to request-body bytes.
pub fn body(value: &Value) -> Vec<u8> {
    value.to_string().into_bytes()
}

/// Extract the message from an `ApiError::BadRequest`; panic on any other
/// variant so a wrong error class fails the test loudly.
pub fn bad_request_message(err: ApiError) -> String {
    match err {
        ApiError::BadRequest(msg) => msg,
        other => panic!("expected ApiError::BadRequest, got {other:?}"),
    }
}
