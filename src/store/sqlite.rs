//! SQLite implementation of `Store` (Agent A, Phase 1A).
//! FROZEN signature in Phase 0; bodies are stubs until Phase 1A.

use async_trait::async_trait;
use sqlx::SqlitePool;

use crate::models::{
    Vehicle, VehicleRefuel, VehicleService, VehicleServiceReminder, VehicleServiceType,
};
use crate::store::{Store, StoreError, SyncCounts};

pub struct SqliteStore {
    pub pool: SqlitePool,
}

impl SqliteStore {
    /// Connect to `path` (creating the file if needed) and run migrations.
    /// The parent directory must exist or be created here (Go parity note:
    /// the Go sqlite driver does NOT create it; we may improve on that).
    pub async fn connect(path: &str) -> Result<Self, StoreError> {
        let _ = path;
        todo!("Phase 1A: pool setup + sqlx::migrate!")
    }
}

#[async_trait]
impl Store for SqliteStore {
    async fn sync_vehicles(&self, rows: Vec<Vehicle>) -> Result<SyncCounts, StoreError> {
        let _ = rows;
        todo!("Phase 1A")
    }
    async fn fetch_vehicles(&self) -> Result<Vec<Vehicle>, StoreError> {
        todo!("Phase 1A")
    }
    async fn count_vehicles(&self) -> Result<i64, StoreError> {
        todo!("Phase 1A")
    }

    async fn sync_vehicle_refuels(
        &self,
        rows: Vec<VehicleRefuel>,
    ) -> Result<SyncCounts, StoreError> {
        let _ = rows;
        todo!("Phase 1A")
    }
    async fn fetch_vehicle_refuels(&self) -> Result<Vec<VehicleRefuel>, StoreError> {
        todo!("Phase 1A")
    }
    async fn count_vehicle_refuels(&self) -> Result<i64, StoreError> {
        todo!("Phase 1A")
    }

    async fn sync_vehicle_service_types(
        &self,
        rows: Vec<VehicleServiceType>,
    ) -> Result<SyncCounts, StoreError> {
        let _ = rows;
        todo!("Phase 1A")
    }
    async fn fetch_vehicle_service_types(&self) -> Result<Vec<VehicleServiceType>, StoreError> {
        todo!("Phase 1A")
    }
    async fn count_vehicle_service_types(&self) -> Result<i64, StoreError> {
        todo!("Phase 1A")
    }

    async fn sync_vehicle_services(
        &self,
        rows: Vec<VehicleService>,
    ) -> Result<SyncCounts, StoreError> {
        let _ = rows;
        todo!("Phase 1A")
    }
    async fn fetch_vehicle_services(&self) -> Result<Vec<VehicleService>, StoreError> {
        todo!("Phase 1A")
    }
    async fn count_vehicle_services(&self) -> Result<i64, StoreError> {
        todo!("Phase 1A")
    }

    async fn sync_vehicle_service_reminders(
        &self,
        rows: Vec<VehicleServiceReminder>,
    ) -> Result<SyncCounts, StoreError> {
        let _ = rows;
        todo!("Phase 1A")
    }
    async fn fetch_vehicle_service_reminders(
        &self,
    ) -> Result<Vec<VehicleServiceReminder>, StoreError> {
        todo!("Phase 1A")
    }
    async fn count_vehicle_service_reminders(&self) -> Result<i64, StoreError> {
        todo!("Phase 1A")
    }
}
