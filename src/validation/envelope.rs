//! Strict decode of the POST envelope `{"version":"6","data":[...]}`.
//! FROZEN signatures in Phase 0; bodies implemented by Agent B (Phase 1B).
//!
//! Parity notes (Go `requests/envelope.go`):
//! - Only `version` and `data` top-level keys are allowed; anything else →
//!   400 `invalid request body: <detail>`.
//! - `data` omitted or `null` behaves as an empty list (the table is wiped,
//!   201 with `upserted_count: 0`) — Go decodes both to a nil slice.
//! - Unreadable body → `ApiError::InvalidBody` (400 `invalid_body`).

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// One raw JSON row, as posted by the client.
pub type Row = serde_json::Map<String, serde_json::Value>;

#[derive(Debug, Clone)]
pub struct Envelope {
    pub version: String,
    pub data: Vec<Row>,
}

/// Decode-only wire shape. `deny_unknown_fields` rejects any top-level key
/// other than `version`/`data` (Go `DisallowUnknownFields`). `version` is a
/// plain `String` with `default`: missing → `""`, any non-string JSON value
/// (number, bool, null, …) → decode error. `data` is `Option` so both omitted
/// and `null` map to `None` → empty list (Go decodes both to a nil slice).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEnvelope {
    #[serde(default)]
    version: String,
    #[serde(default)]
    data: Option<Vec<Row>>,
}

/// Strict envelope decode (unknown top-level key → 400).
///
/// Every decode failure — malformed JSON, unknown top-level key, non-string
/// `version`, non-array `data`, non-object row — becomes
/// `BadRequest("invalid request body: <detail>")`, mirroring Go's
/// `fmt.Errorf("invalid request body: %w", err)`. The `<detail>` wording is
/// serde_json's (Go's `encoding/json` phrases it differently); the frozen
/// contract pins the prefix, not the library-specific detail.
pub fn decode_envelope(body: &[u8]) -> Result<Envelope, ApiError> {
    let raw: RawEnvelope = serde_json::from_slice(body)
        .map_err(|err| ApiError::BadRequest(format!("invalid request body: {err}")))?;
    Ok(Envelope {
        version: raw.version,
        data: raw.data.unwrap_or_default(),
    })
}

/// Convert validated raw rows into the concrete model type, rejecting JSON
/// type mismatches (Go `Remarshal`). Row-level checks must run first.
///
/// The first failing row wins: `collect` into `Result` short-circuits on the
/// first `Err`, matching Go's single `json.Decode` over the whole slice.
pub fn rows_into<T: DeserializeOwned>(rows: Vec<Row>) -> Result<Vec<T>, ApiError> {
    rows.into_iter()
        .map(|row| {
            serde_json::from_value(serde_json::Value::Object(row))
                .map_err(|err| ApiError::BadRequest(format!("invalid request body: {err}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::{
        Vehicle, VehicleRefuel, VehicleService, VehicleServiceReminder, VehicleServiceType,
    };
    use crate::validation::fixtures as f;

    // ---- decode_envelope: happy path, one per table ----

    #[test]
    fn decode_envelope_accepts_vehicles_payload() {
        let env = decode_envelope(&f::body(&f::envelope(json!([f::vehicle()])))).unwrap();
        assert_eq!(env.version, "6");
        assert_eq!(env.data, f::rows(&[f::vehicle()]));
    }

    #[test]
    fn decode_envelope_accepts_vehicle_refuels_payload() {
        let env = decode_envelope(&f::body(&f::envelope(json!([f::refuel()])))).unwrap();
        assert_eq!(env.data, f::rows(&[f::refuel()]));
    }

    #[test]
    fn decode_envelope_accepts_vehicle_service_types_payload() {
        let env = decode_envelope(&f::body(&f::envelope(json!([f::service_type()])))).unwrap();
        assert_eq!(env.data, f::rows(&[f::service_type()]));
    }

    #[test]
    fn decode_envelope_accepts_vehicle_services_payload() {
        let env = decode_envelope(&f::body(&f::envelope(json!([f::service()])))).unwrap();
        assert_eq!(env.data, f::rows(&[f::service()]));
    }

    #[test]
    fn decode_envelope_accepts_vehicle_service_reminders_payload() {
        let env = decode_envelope(&f::body(&f::envelope(json!([f::reminder()])))).unwrap();
        assert_eq!(env.data, f::rows(&[f::reminder()]));
    }

    // ---- decode_envelope: unknown top-level key, one per table ----
    // The `<detail>` wording is serde_json's; the frozen contract pins the
    // `invalid request body: ` prefix, so assert prefix + the offending key.

    #[test]
    fn decode_envelope_rejects_unknown_top_level_key_for_vehicles() {
        let body = f::body(&json!({"version":"6","data":[f::vehicle()],"extra":1}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `extra`"), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_unknown_top_level_key_for_vehicle_refuels() {
        let body = f::body(&json!({"version":"6","data":[f::refuel()],"extra":1}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `extra`"), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_unknown_top_level_key_for_vehicle_service_types() {
        let body = f::body(&json!({"version":"6","data":[f::service_type()],"extra":1}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `extra`"), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_unknown_top_level_key_for_vehicle_services() {
        let body = f::body(&json!({"version":"6","data":[f::service()],"extra":1}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `extra`"), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_unknown_top_level_key_for_vehicle_service_reminders() {
        let body = f::body(&json!({"version":"6","data":[f::reminder()],"extra":1}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `extra`"), "got: {msg}");
    }

    // ---- decode_envelope: parity corner cases ----

    #[test]
    fn decode_envelope_omitted_data_yields_empty_rows() {
        let env = decode_envelope(&f::body(&json!({"version":"6"}))).unwrap();
        assert!(
            env.data.is_empty(),
            "omitted data must decode to empty rows"
        );
    }

    #[test]
    fn decode_envelope_null_data_yields_empty_rows() {
        let env = decode_envelope(&f::body(&json!({"version":"6","data":null}))).unwrap();
        assert!(env.data.is_empty(), "null data must decode to empty rows");
    }

    #[test]
    fn decode_envelope_empty_data_array_yields_empty_rows() {
        let env = decode_envelope(&f::body(&f::envelope(json!([])))).unwrap();
        assert!(env.data.is_empty());
    }

    #[test]
    fn decode_envelope_missing_version_yields_empty_string() {
        let env = decode_envelope(&f::body(&json!({"data":[]}))).unwrap();
        assert_eq!(env.version, "");
    }

    #[test]
    fn decode_envelope_rejects_non_string_version() {
        let body = f::body(&json!({"version":6,"data":[]}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_null_version() {
        let body = f::body(&json!({"version":null,"data":[]}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_malformed_json() {
        let msg = f::bad_request_message(decode_envelope(b"{not json").unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_empty_body() {
        let msg = f::bad_request_message(decode_envelope(b"").unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_non_object_body() {
        let msg = f::bad_request_message(decode_envelope(b"[1,2]").unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_non_array_data() {
        let body = f::body(&json!({"version":"6","data":"oops"}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    #[test]
    fn decode_envelope_rejects_non_object_row() {
        let body = f::body(&json!({"version":"6","data":[1]}));
        let msg = f::bad_request_message(decode_envelope(&body).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
    }

    // ---- rows_into: happy path (full round-trip), one per table ----

    #[test]
    fn rows_into_converts_vehicles_row() {
        let models: Vec<Vehicle> = rows_into(f::rows(&[f::vehicle()])).unwrap();
        assert_eq!(
            serde_json::to_value(&models).unwrap(),
            json!([f::vehicle()])
        );
    }

    #[test]
    fn rows_into_converts_vehicle_refuels_row() {
        let models: Vec<VehicleRefuel> = rows_into(f::rows(&[f::refuel()])).unwrap();
        assert_eq!(serde_json::to_value(&models).unwrap(), json!([f::refuel()]));
    }

    #[test]
    fn rows_into_converts_vehicle_service_types_row() {
        let models: Vec<VehicleServiceType> = rows_into(f::rows(&[f::service_type()])).unwrap();
        assert_eq!(
            serde_json::to_value(&models).unwrap(),
            json!([f::service_type()])
        );
    }

    #[test]
    fn rows_into_converts_vehicle_services_row() {
        let models: Vec<VehicleService> = rows_into(f::rows(&[f::service()])).unwrap();
        assert_eq!(
            serde_json::to_value(&models).unwrap(),
            json!([f::service()])
        );
    }

    #[test]
    fn rows_into_converts_vehicle_service_reminders_row() {
        let models: Vec<VehicleServiceReminder> = rows_into(f::rows(&[f::reminder()])).unwrap();
        assert_eq!(
            serde_json::to_value(&models).unwrap(),
            json!([f::reminder()])
        );
    }

    #[test]
    fn rows_into_empty_rows_yields_empty_vec() {
        let models: Vec<Vehicle> = rows_into(Vec::new()).unwrap();
        assert!(models.is_empty());
    }

    // ---- rows_into: JSON type mismatch, one per table ----

    #[test]
    fn rows_into_rejects_vehicle_year_as_string() {
        let mut row = f::vehicle();
        row["year"] = json!("2020");
        let msg = f::bad_request_message(rows_into::<Vehicle>(f::rows(&[row])).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("invalid type"), "got: {msg}");
    }

    #[test]
    fn rows_into_rejects_refuel_date_as_float() {
        let mut row = f::refuel();
        row["date"] = json!(19000.5);
        let msg = f::bad_request_message(rows_into::<VehicleRefuel>(f::rows(&[row])).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("invalid type"), "got: {msg}");
    }

    #[test]
    fn rows_into_rejects_service_type_icon_as_number() {
        let mut row = f::service_type();
        row["icon"] = json!(5);
        let msg =
            f::bad_request_message(rows_into::<VehicleServiceType>(f::rows(&[row])).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("invalid type"), "got: {msg}");
    }

    #[test]
    fn rows_into_rejects_service_amount_as_string() {
        let mut row = f::service();
        row["amount"] = json!("120.5");
        let msg = f::bad_request_message(rows_into::<VehicleService>(f::rows(&[row])).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("invalid type"), "got: {msg}");
    }

    #[test]
    fn rows_into_rejects_reminder_every_as_string() {
        let mut row = f::reminder();
        row["every"] = json!("10000");
        let msg = f::bad_request_message(
            rows_into::<VehicleServiceReminder>(f::rows(&[row])).unwrap_err(),
        );
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("invalid type"), "got: {msg}");
    }

    #[test]
    fn rows_into_rejects_unknown_row_field() {
        let mut row = f::vehicle();
        row["bogus"] = json!(1);
        let msg = f::bad_request_message(rows_into::<Vehicle>(f::rows(&[row])).unwrap_err());
        assert!(msg.starts_with("invalid request body: "), "got: {msg}");
        assert!(msg.contains("unknown field `bogus`"), "got: {msg}");
    }

    #[test]
    fn rows_into_reports_first_failing_row() {
        let mut bad = f::vehicle();
        bad["year"] = json!("2020");
        let result = rows_into::<Vehicle>(f::rows(&[f::vehicle(), bad]));
        assert!(
            result.is_err(),
            "a later bad row must still fail conversion"
        );
    }

    // ---- rows_into: optional fields omitted vs null (tables that have them) ----

    #[test]
    fn rows_into_vehicle_optionals_omitted_become_none() {
        let mut row = f::vehicle();
        row.as_object_mut().unwrap().remove("purchase_date");
        row.as_object_mut().unwrap().remove("purchase_odometer");
        let models: Vec<Vehicle> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (models[0].purchase_date, models[0].purchase_odometer),
            (None, None)
        );
    }

    #[test]
    fn rows_into_vehicle_optionals_null_become_none() {
        let mut row = f::vehicle();
        row["purchase_date"] = json!(null);
        row["purchase_odometer"] = json!(null);
        let models: Vec<Vehicle> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (models[0].purchase_date, models[0].purchase_odometer),
            (None, None)
        );
    }

    #[test]
    fn rows_into_refuel_optionals_omitted_become_none() {
        let mut row = f::refuel();
        for key in ["tank_status", "place", "odometer"] {
            row.as_object_mut().unwrap().remove(key);
        }
        let models: Vec<VehicleRefuel> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (
                models[0].tank_status,
                models[0].place.clone(),
                models[0].odometer
            ),
            (None, None, None)
        );
    }

    #[test]
    fn rows_into_refuel_optionals_null_become_none() {
        let mut row = f::refuel();
        for key in ["tank_status", "place", "odometer"] {
            row[key] = json!(null);
        }
        let models: Vec<VehicleRefuel> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (
                models[0].tank_status,
                models[0].place.clone(),
                models[0].odometer
            ),
            (None, None, None)
        );
    }

    #[test]
    fn rows_into_service_optionals_omitted_become_none() {
        let mut row = f::service();
        for key in ["place", "notes", "odometer"] {
            row.as_object_mut().unwrap().remove(key);
        }
        let models: Vec<VehicleService> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (
                models[0].place.clone(),
                models[0].notes.clone(),
                models[0].odometer
            ),
            (None, None, None)
        );
    }

    #[test]
    fn rows_into_service_optionals_null_become_none() {
        let mut row = f::service();
        for key in ["place", "notes", "odometer"] {
            row[key] = json!(null);
        }
        let models: Vec<VehicleService> = rows_into(f::rows(&[row])).unwrap();
        assert_eq!(
            (
                models[0].place.clone(),
                models[0].notes.clone(),
                models[0].odometer
            ),
            (None, None, None)
        );
    }
}
