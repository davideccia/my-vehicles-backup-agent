//! Per-table field specs + row validation. FROZEN in Phase 0; bodies
//! implemented by Agent B.
//!
//! Exact 400 message formats:
//! - unknown row field:   `data[{i}]: unknown field "{key}"`
//! - missing/null required: `data[{i}]: "{name}" is required`
//! - enum mismatch:       `data[{i}]: "{name}" must be one of [PETROL DIESEL]`
//!   (space-separated inside brackets)
//! - duplicate id:        `duplicate id "{id}" in payload`
//! - cross-field (reminders only, schema v7):
//!   `data[{i}]: "interval_value" and "interval_unit" must be both set or both null`
//!   `data[{i}]: "every" or "interval_value"/"interval_unit" is required`
//!
//! Check order per row: unknown keys first, then required/enum in spec
//! field order, then the table's `row_check`; duplicate-id check runs after
//! all rows pass.

use crate::error::ApiError;
use crate::validation::envelope::Row;

#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub name: &'static str,
    pub required: bool,
    /// Empty slice = no enum constraint.
    pub enum_values: &'static [&'static str],
}

/// Cross-field rule over one raw row: `Some(detail)` on violation, where
/// `detail` is the message without the `data[{i}]: ` prefix.
pub type RowCheck = fn(&Row) -> Option<&'static str>;

#[derive(Debug, Clone, Copy)]
pub struct TableSpec {
    pub fields: &'static [FieldSpec],
    /// Runs after every per-field check of the row has passed.
    pub row_check: Option<RowCheck>,
}

pub static VEHICLE_SPEC: TableSpec = TableSpec {
    fields: &[
        FieldSpec {
            name: "id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "plate_number",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "brand",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "model",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "year",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "fuel_type",
            required: true,
            enum_values: &["PETROL", "DIESEL"],
        },
        FieldSpec {
            name: "fuel_unit",
            required: true,
            enum_values: &["LITERS"],
        },
        FieldSpec {
            name: "purchase_date",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "purchase_odometer",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "color",
            required: true,
            enum_values: &[],
        },
    ],
    row_check: None,
};

pub static VEHICLE_REFUEL_SPEC: TableSpec = TableSpec {
    fields: &[
        FieldSpec {
            name: "id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "vehicle_id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "date",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "unit_price",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "liters",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "total_price",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "tank_status",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "place",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "odometer",
            required: false,
            enum_values: &[],
        },
    ],
    row_check: None,
};

pub static VEHICLE_SERVICE_TYPE_SPEC: TableSpec = TableSpec {
    fields: &[
        FieldSpec {
            name: "id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "icon",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "label",
            required: true,
            enum_values: &[],
        },
    ],
    row_check: None,
};

pub static VEHICLE_SERVICE_SPEC: TableSpec = TableSpec {
    fields: &[
        FieldSpec {
            name: "id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "vehicle_id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "vehicle_service_type_id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "date",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "amount",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "place",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "notes",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "odometer",
            required: false,
            enum_values: &[],
        },
    ],
    row_check: None,
};

pub static VEHICLE_SERVICE_REMINDER_SPEC: TableSpec = TableSpec {
    fields: &[
        FieldSpec {
            name: "id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "vehicle_id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "vehicle_service_type_id",
            required: true,
            enum_values: &[],
        },
        FieldSpec {
            name: "every",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "interval_value",
            required: false,
            enum_values: &[],
        },
        FieldSpec {
            name: "interval_unit",
            required: false,
            enum_values: &["DAYS", "MONTHS", "YEARS"],
        },
        FieldSpec {
            name: "created_at",
            required: false,
            enum_values: &[],
        },
    ],
    row_check: Some(reminder_cadence_check),
};

/// A reminder needs a km cadence (`every`) and/or a time cadence, and the
/// time cadence is the `interval_value` + `interval_unit` pair: both set or
/// both null. "Set" means present and non-null, as for required fields.
///
/// The pair rule runs first: a half-set pair is reported as such, not as a
/// missing cadence. Value ranges (> 0, per-unit caps) are the app's job.
fn reminder_cadence_check(row: &Row) -> Option<&'static str> {
    let is_set = |name: &str| row.get(name).is_some_and(|value| !value.is_null());
    let has_value = is_set("interval_value");
    let has_unit = is_set("interval_unit");

    if has_value != has_unit {
        return Some("\"interval_value\" and \"interval_unit\" must be both set or both null");
    }
    if !is_set("every") && !has_value {
        return Some("\"every\" or \"interval_value\"/\"interval_unit\" is required");
    }
    None
}

/// First violation wins (400 `BadRequest`); `Ok(())` if every row passes.
/// Required = present AND non-null; JSON type checks happen later in
/// `rows_into`. Enum check applies only to present, non-null values.
///
/// Per row, every unknown key is rejected before any required/enum check,
/// then fields are checked in spec order, then `spec.row_check` runs.
pub fn validate_rows(rows: &[Row], spec: &TableSpec) -> Result<(), ApiError> {
    for (i, row) in rows.iter().enumerate() {
        for key in row.keys() {
            if !spec.fields.iter().any(|field| field.name == key) {
                return Err(ApiError::BadRequest(format!(
                    "data[{i}]: unknown field \"{key}\""
                )));
            }
        }

        for field in spec.fields {
            // Present AND non-null; `null` is treated like missing.
            let value = row.get(field.name).filter(|value| !value.is_null());

            if field.required && value.is_none() {
                return Err(ApiError::BadRequest(format!(
                    "data[{i}]: \"{}\" is required",
                    field.name
                )));
            }

            if field.enum_values.is_empty() {
                continue;
            }
            let Some(value) = value else {
                continue;
            };
            // A non-string value fails the enum check with the same message.
            let allowed = value
                .as_str()
                .is_some_and(|s| field.enum_values.contains(&s));
            if !allowed {
                return Err(ApiError::BadRequest(format!(
                    "data[{i}]: \"{}\" must be one of [{}]",
                    field.name,
                    field.enum_values.join(" ")
                )));
            }
        }

        if let Some(detail) = spec.row_check.and_then(|check| check(row)) {
            return Err(ApiError::BadRequest(format!("data[{i}]: {detail}")));
        }
    }
    Ok(())
}

/// First id appearing more than once, or `None`. Non-string/missing ids count
/// as `""`.
///
/// A duplicate *empty* id is not a 400: missing ids are already rejected by
/// the required check, and non-string ids pass the required check but fail
/// later in `rows_into`. The handler must therefore ignore `Some("")` (e.g.
/// `.filter(|id| !id.is_empty())`) before formatting
/// `duplicate id "{id}" in payload`.
pub fn duplicate_id(rows: &[Row]) -> Option<String> {
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    for row in rows {
        let id = row
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !seen.insert(id) {
            return Some(id.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::validation::fixtures as f;

    /// Setup helper: drop a key from a row fixture.
    fn without(mut row: Value, key: &str) -> Value {
        row.as_object_mut().unwrap().remove(key);
        row
    }

    /// Setup helper: overwrite a key in a row fixture.
    fn with(mut row: Value, key: &str, value: Value) -> Value {
        row[key] = value;
        row
    }

    // ---- validate_rows: happy path, one per table ----

    #[test]
    fn validate_rows_accepts_valid_vehicle_row() {
        assert!(validate_rows(&f::rows(&[f::vehicle()]), &VEHICLE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_valid_refuel_row() {
        assert!(validate_rows(&f::rows(&[f::refuel()]), &VEHICLE_REFUEL_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_valid_service_type_row() {
        assert!(validate_rows(&f::rows(&[f::service_type()]), &VEHICLE_SERVICE_TYPE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_valid_service_row() {
        assert!(validate_rows(&f::rows(&[f::service()]), &VEHICLE_SERVICE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_valid_reminder_row() {
        assert!(validate_rows(&f::rows(&[f::reminder()]), &VEHICLE_SERVICE_REMINDER_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_empty_rows() {
        assert!(validate_rows(&[], &VEHICLE_SPEC).is_ok());
    }

    // ---- validate_rows: unknown row field, one per table (exact message) ----

    #[test]
    fn validate_rows_rejects_unknown_vehicle_field() {
        let row = with(f::vehicle(), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    #[test]
    fn validate_rows_rejects_unknown_refuel_field() {
        let row = with(f::refuel(), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_REFUEL_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    #[test]
    fn validate_rows_rejects_unknown_service_type_field() {
        let row = with(f::service_type(), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_TYPE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    #[test]
    fn validate_rows_rejects_unknown_service_field() {
        let row = with(f::service(), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    #[test]
    fn validate_rows_rejects_unknown_reminder_field() {
        let row = with(f::reminder(), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    // ---- validate_rows: missing required, one per table (exact message) ----

    #[test]
    fn validate_rows_rejects_missing_vehicle_id() {
        let row = without(f::vehicle(), "id");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_missing_refuel_id() {
        let row = without(f::refuel(), "id");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_REFUEL_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_missing_service_type_id() {
        let row = without(f::service_type(), "id");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_TYPE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_missing_service_id() {
        let row = without(f::service(), "id");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_missing_reminder_id() {
        let row = without(f::reminder(), "id");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    // ---- validate_rows: null required, one per table (exact message) ----

    #[test]
    fn validate_rows_rejects_null_vehicle_id() {
        let row = with(f::vehicle(), "id", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_null_refuel_id() {
        let row = with(f::refuel(), "id", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_REFUEL_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_null_service_type_id() {
        let row = with(f::service_type(), "id", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_TYPE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_null_service_id() {
        let row = with(f::service(), "id", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_rejects_null_reminder_id() {
        let row = with(f::reminder(), "id", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    // ---- validate_rows: optional fields omitted vs null (tables that have them) ----

    #[test]
    fn validate_rows_accepts_vehicle_optionals_omitted() {
        let row = without(without(f::vehicle(), "purchase_date"), "purchase_odometer");
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_vehicle_optionals_null() {
        let row = with(
            with(f::vehicle(), "purchase_date", json!(null)),
            "purchase_odometer",
            json!(null),
        );
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_refuel_optionals_omitted() {
        let row = ["tank_status", "place", "odometer"]
            .into_iter()
            .fold(f::refuel(), without);
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_REFUEL_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_refuel_optionals_null() {
        let row = ["tank_status", "place", "odometer"]
            .into_iter()
            .fold(f::refuel(), |row, key| with(row, key, json!(null)));
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_REFUEL_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_service_optionals_omitted() {
        let row = ["place", "notes", "odometer"]
            .into_iter()
            .fold(f::service(), without);
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_service_optionals_null() {
        let row = ["place", "notes", "odometer"]
            .into_iter()
            .fold(f::service(), |row, key| with(row, key, json!(null)));
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_SPEC).is_ok());
    }

    // ---- validate_rows: enum checks (vehicles only) ----

    #[test]
    fn validate_rows_rejects_unknown_fuel_type() {
        let row = with(f::vehicle(), "fuel_type", json!("ELECTRIC"));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"fuel_type\" must be one of [PETROL DIESEL]"
        );
    }

    #[test]
    fn validate_rows_rejects_unknown_fuel_unit() {
        let row = with(f::vehicle(), "fuel_unit", json!("GALLONS"));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"fuel_unit\" must be one of [LITERS]"
        );
    }

    #[test]
    fn validate_rows_rejects_non_string_fuel_type() {
        let row = with(f::vehicle(), "fuel_type", json!(6));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"fuel_type\" must be one of [PETROL DIESEL]"
        );
    }

    #[test]
    fn validate_rows_accepts_diesel_fuel_type() {
        let row = with(f::vehicle(), "fuel_type", json!("DIESEL"));
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_rejects_null_fuel_type_as_required_before_enum() {
        let row = with(f::vehicle(), "fuel_type", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"fuel_type\" is required"
        );
    }

    // ---- validate_rows: check order and row index ----

    #[test]
    fn validate_rows_checks_unknown_keys_before_required() {
        let row = with(without(f::vehicle(), "id"), "bogus", json!(1));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: unknown field \"bogus\""
        );
    }

    #[test]
    fn validate_rows_checks_required_in_spec_field_order() {
        let row = without(without(f::vehicle(), "plate_number"), "brand");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"plate_number\" is required"
        );
    }

    #[test]
    fn validate_rows_reports_offending_row_index() {
        let rows = f::rows(&[f::vehicle(), without(f::vehicle(), "id")]);
        let err = validate_rows(&rows, &VEHICLE_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[1]: \"id\" is required");
    }

    // ---- validate_rows: reminder cadence (schema v7) ----

    #[test]
    fn validate_rows_accepts_reminder_with_km_cadence_only() {
        let row = without(without(f::reminder(), "interval_value"), "interval_unit");
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_reminder_with_time_cadence_only() {
        let row = with(f::reminder(), "every", json!(null));
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_reminder_with_both_cadences() {
        assert!(validate_rows(&f::rows(&[f::reminder()]), &VEHICLE_SERVICE_REMINDER_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_accepts_reminder_without_created_at() {
        let row = with(f::reminder(), "created_at", json!(null));
        assert!(validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).is_ok());
    }

    #[test]
    fn validate_rows_rejects_unknown_interval_unit() {
        let row = with(f::reminder(), "interval_unit", json!("WEEKS"));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"interval_unit\" must be one of [DAYS MONTHS YEARS]"
        );
    }

    #[test]
    fn validate_rows_rejects_interval_value_without_unit() {
        let row = with(f::reminder(), "interval_unit", json!(null));
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"interval_value\" and \"interval_unit\" must be both set or both null"
        );
    }

    #[test]
    fn validate_rows_rejects_interval_unit_without_value() {
        let row = without(f::reminder(), "interval_value");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"interval_value\" and \"interval_unit\" must be both set or both null"
        );
    }

    #[test]
    fn validate_rows_reports_half_set_interval_before_missing_cadence() {
        let row = without(without(f::reminder(), "every"), "interval_unit");
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"interval_value\" and \"interval_unit\" must be both set or both null"
        );
    }

    #[test]
    fn validate_rows_rejects_reminder_without_any_cadence() {
        let row = json!({
            "id": "rm-1",
            "vehicle_id": "v-1",
            "vehicle_service_type_id": "st-1",
            "every": null,
            "interval_value": null,
            "interval_unit": null
        });
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[0]: \"every\" or \"interval_value\"/\"interval_unit\" is required"
        );
    }

    #[test]
    fn validate_rows_runs_row_check_after_field_checks() {
        let row = json!({
            "vehicle_id": "v-1",
            "vehicle_service_type_id": "st-1"
        });
        let err = validate_rows(&f::rows(&[row]), &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(f::bad_request_message(err), "data[0]: \"id\" is required");
    }

    #[test]
    fn validate_rows_reports_row_check_with_offending_row_index() {
        let rows = f::rows(&[
            f::reminder(),
            with(f::reminder(), "interval_value", json!(null)),
        ]);
        let err = validate_rows(&rows, &VEHICLE_SERVICE_REMINDER_SPEC).unwrap_err();
        assert_eq!(
            f::bad_request_message(err),
            "data[1]: \"interval_value\" and \"interval_unit\" must be both set or both null"
        );
    }

    // ---- duplicate_id: one per table ----

    #[test]
    fn duplicate_id_finds_duplicate_vehicle_id() {
        let rows = f::rows(&[f::vehicle(), f::vehicle()]);
        assert_eq!(duplicate_id(&rows), Some("v-1".to_owned()));
    }

    #[test]
    fn duplicate_id_finds_duplicate_refuel_id() {
        let rows = f::rows(&[f::refuel(), f::refuel()]);
        assert_eq!(duplicate_id(&rows), Some("r-1".to_owned()));
    }

    #[test]
    fn duplicate_id_finds_duplicate_service_type_id() {
        let rows = f::rows(&[f::service_type(), f::service_type()]);
        assert_eq!(duplicate_id(&rows), Some("st-1".to_owned()));
    }

    #[test]
    fn duplicate_id_finds_duplicate_service_id() {
        let rows = f::rows(&[f::service(), f::service()]);
        assert_eq!(duplicate_id(&rows), Some("s-1".to_owned()));
    }

    #[test]
    fn duplicate_id_finds_duplicate_reminder_id() {
        let rows = f::rows(&[f::reminder(), f::reminder()]);
        assert_eq!(duplicate_id(&rows), Some("rm-1".to_owned()));
    }

    // ---- duplicate_id: edge cases ----

    #[test]
    fn duplicate_id_returns_none_for_unique_ids() {
        let rows = f::rows(&[f::vehicle(), with(f::vehicle(), "id", json!("v-2"))]);
        assert_eq!(duplicate_id(&rows), None);
    }

    #[test]
    fn duplicate_id_returns_none_for_empty_rows() {
        assert_eq!(duplicate_id(&[]), None);
    }

    #[test]
    fn duplicate_id_returns_first_duplicated_id() {
        let a = with(f::vehicle(), "id", json!("a"));
        let b = with(f::vehicle(), "id", json!("b"));
        let rows = f::rows(&[a.clone(), b.clone(), a, b]);
        assert_eq!(duplicate_id(&rows), Some("a".to_owned()));
    }

    #[test]
    fn duplicate_id_counts_missing_id_as_empty_string() {
        let rows = f::rows(&[without(f::vehicle(), "id"), without(f::vehicle(), "id")]);
        assert_eq!(duplicate_id(&rows), Some(String::new()));
    }

    #[test]
    fn duplicate_id_counts_non_string_id_as_empty_string() {
        let rows = f::rows(&[
            with(f::vehicle(), "id", json!(5)),
            with(f::vehicle(), "id", json!(6)),
        ]);
        assert_eq!(duplicate_id(&rows), Some(String::new()));
    }
}
