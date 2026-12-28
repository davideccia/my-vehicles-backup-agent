//! Row models for the five backup tables (wire contract §1.3).
//!
//! FROZEN in Phase 0 — shared by all workstreams. Field names are snake_case
//! on the wire; dates are epoch-day integers; optional fields accept omitted
//! or `null` on input and serialize as `null` on output (Go parity: the Go
//! models have no `omitempty`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FuelType {
    #[serde(rename = "PETROL")]
    Petrol,
    #[serde(rename = "DIESEL")]
    Diesel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FuelUnit {
    #[serde(rename = "LITERS")]
    Liters,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub id: String,
    pub plate_number: String,
    pub brand: String,
    pub model: String,
    pub year: i64,
    pub fuel_type: FuelType,
    pub fuel_unit: FuelUnit,
    #[serde(default)]
    pub purchase_date: Option<i64>,
    #[serde(default)]
    pub purchase_odometer: Option<i64>,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleRefuel {
    pub id: String,
    pub vehicle_id: String,
    pub date: i64,
    pub unit_price: f64,
    pub liters: f64,
    pub total_price: f64,
    #[serde(default)]
    pub tank_status: Option<i64>,
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub odometer: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleServiceType {
    pub id: String,
    pub icon: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleService {
    pub id: String,
    pub vehicle_id: String,
    pub vehicle_service_type_id: String,
    pub date: i64,
    pub amount: f64,
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub odometer: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleServiceReminder {
    pub id: String,
    pub vehicle_id: String,
    pub vehicle_service_type_id: String,
    pub every: i64,
}
