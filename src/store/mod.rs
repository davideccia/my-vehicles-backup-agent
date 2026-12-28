//! Storage seam. FROZEN in Phase 0: the `Store` trait is the contract
//! between Agent A (SQLite impl) and Agent D (handlers, mock impl).
//!
//! Per-table methods (instead of a generic `sync_table<T>`) keep the trait
//! dyn-compatible (`web::Data<Arc<dyn Store>>`) and type-safe. A future
//! Postgres/MySQL impl is additive (Phase 0 decision #3).

pub mod sqlite;

use async_trait::async_trait;

use crate::models::{
    Vehicle, VehicleRefuel, VehicleService, VehicleServiceReminder, VehicleServiceType,
};

/// Result of a full-table mirror sync (POST /backup/{table}).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncCounts {
    /// Rows in the payload (the table's new full content).
    pub upserted_count: usize,
    /// Pre-existing rows whose id was not in the payload.
    pub deleted_count: usize,
}

/// Opaque storage failure → 500 `internal_error` (logged, never leaked).
#[derive(Debug, thiserror::Error)]
#[error("store error: {0}")]
pub struct StoreError(#[source] pub Box<dyn std::error::Error + Send + Sync>);

impl From<sqlx::Error> for StoreError {
    fn from(err: sqlx::Error) -> Self {
        Self(Box::new(err))
    }
}

/// Semantics (wire contract §1.2, Go `services.SyncTable`):
/// - `sync_*`: replace the table's full content in ONE transaction
///   (delete-all + insert-all is fine; no server-managed columns). Empty
///   rows wipe the table. `deleted_count` = pre-existing rows whose id is
///   not in the payload. Failure leaves the table untouched.
/// - `fetch_*`: whole table, unordered, unpaginated.
/// - `count_*`: `COUNT(*)` for /dashboard/stats.
#[async_trait]
pub trait Store: Send + Sync {
    async fn sync_vehicles(&self, rows: Vec<Vehicle>) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicles(&self) -> Result<Vec<Vehicle>, StoreError>;
    async fn count_vehicles(&self) -> Result<i64, StoreError>;

    async fn sync_vehicle_refuels(
        &self,
        rows: Vec<VehicleRefuel>,
    ) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicle_refuels(&self) -> Result<Vec<VehicleRefuel>, StoreError>;
    async fn count_vehicle_refuels(&self) -> Result<i64, StoreError>;

    async fn sync_vehicle_service_types(
        &self,
        rows: Vec<VehicleServiceType>,
    ) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicle_service_types(&self) -> Result<Vec<VehicleServiceType>, StoreError>;
    async fn count_vehicle_service_types(&self) -> Result<i64, StoreError>;

    async fn sync_vehicle_services(
        &self,
        rows: Vec<VehicleService>,
    ) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicle_services(&self) -> Result<Vec<VehicleService>, StoreError>;
    async fn count_vehicle_services(&self) -> Result<i64, StoreError>;

    async fn sync_vehicle_service_reminders(
        &self,
        rows: Vec<VehicleServiceReminder>,
    ) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicle_service_reminders(
        &self,
    ) -> Result<Vec<VehicleServiceReminder>, StoreError>;
    async fn count_vehicle_service_reminders(&self) -> Result<i64, StoreError>;
}
