//! Per-table field specs + row validation (Go `requests/table_spec.go` and
//! `backup_specs.go`). FROZEN in Phase 0; bodies implemented by Agent B.
//!
//! Exact 400 message formats (Go parity):
//! - unknown row field:   `data[{i}]: unknown field "{key}"`
//! - missing/null required: `data[{i}]: "{name}" is required`
//! - enum mismatch:       `data[{i}]: "{name}" must be one of [PETROL DIESEL]`
//!   (Go `%v` of a string slice: space-separated inside brackets)
//! - duplicate id:        `duplicate id "{id}" in payload`
//!
//! Check order per row: unknown keys first, then required/enum in spec
//! field order; duplicate-id check runs after all rows pass.

use crate::error::ApiError;
use crate::validation::envelope::Row;

#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub name: &'static str,
    pub required: bool,
    /// Empty slice = no enum constraint.
    pub enum_values: &'static [&'static str],
}

#[derive(Debug, Clone, Copy)]
pub struct TableSpec {
    pub fields: &'static [FieldSpec],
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
            required: true,
            enum_values: &[],
        },
    ],
};

/// First violation wins (400 `BadRequest`); `Ok(())` if every row passes.
/// Required = present AND non-null; JSON type checks happen later in
/// `rows_into`. Enum check applies only to present, non-null values.
pub fn validate_rows(rows: &[Row], spec: &TableSpec) -> Result<(), ApiError> {
    let _ = (rows, spec);
    todo!("Phase 1B")
}

/// First id appearing more than once, or `None`. Non-string ids count as
/// `""` (Go parity; they are rejected earlier by required/type checks).
pub fn duplicate_id(rows: &[Row]) -> Option<String> {
    let _ = rows;
    todo!("Phase 1B")
}
