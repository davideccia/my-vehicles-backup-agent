//! SQLite implementation of `Store` (Agent A, Phase 1A).
//!
//! Semantics: one transaction per sync — select existing ids, compute
//! `deleted_count`, delete-all, insert-all in chunks of ≤200 rows (SQLite
//! bind-variable ceiling). Any
//! failure rolls back, leaving the table untouched. `fetch_*` returns the
//! whole table unordered; `count_*` is `COUNT(*)`.

use std::collections::HashSet;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use async_trait::async_trait;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{QueryBuilder, Row, SqliteConnection, SqlitePool};

use crate::models::{
    FuelType, FuelUnit, IntervalUnit, Vehicle, VehicleRefuel, VehicleService,
    VehicleServiceReminder, VehicleServiceType,
};
use crate::store::{Store, StoreError, SyncCounts};

/// Caps rows per INSERT statement to stay under SQLite's bind-variable
/// ceiling (999) regardless of how many columns a table has.
const INSERT_CHUNK_SIZE: usize = 200;

pub struct SqliteStore {
    pub pool: SqlitePool,
}

impl SqliteStore {
    /// Connect to `path` (creating the file if needed) and run migrations.
    /// Creates the parent directory if missing.
    pub async fn connect(path: &str) -> Result<Self, StoreError> {
        // One-time startup work, not on the request path: std::fs is fine.
        if let Some(parent) = Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| StoreError(Box::new(err)))?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new().connect_with(options).await?;
        sqlx::migrate!("./src/store/migrations")
            .run(&pool)
            .await
            .map_err(|err| StoreError(Box::new(err)))?;
        Ok(Self { pool })
    }
}

/// Id accessor for the generic sync core (`deleted_count` computation).
trait RowId {
    fn row_id(&self) -> &str;
}

impl RowId for Vehicle {
    fn row_id(&self) -> &str {
        &self.id
    }
}

impl RowId for VehicleRefuel {
    fn row_id(&self) -> &str {
        &self.id
    }
}

impl RowId for VehicleServiceType {
    fn row_id(&self) -> &str {
        &self.id
    }
}

impl RowId for VehicleService {
    fn row_id(&self) -> &str {
        &self.id
    }
}

impl RowId for VehicleServiceReminder {
    fn row_id(&self) -> &str {
        &self.id
    }
}

type InsertFuture<'a> = Pin<Box<dyn Future<Output = Result<(), sqlx::Error>> + Send + 'a>>;

/// Full-table mirror in ONE transaction: select existing
/// ids, count those absent from the payload, delete-all, then insert the
/// payload in chunks. `table` is always a compile-time constant, never user
/// input. Any error rolls the transaction back, leaving the table untouched.
async fn sync_table<T, F>(
    pool: &SqlitePool,
    table: &str,
    rows: &[T],
    insert_chunk: F,
) -> Result<SyncCounts, StoreError>
where
    T: RowId + Sync,
    F: for<'a> Fn(&'a mut SqliteConnection, &'a [T]) -> InsertFuture<'a>,
{
    let mut tx = pool.begin().await?;

    let existing_ids: Vec<String> = sqlx::query_scalar(&format!("SELECT id FROM {table}"))
        .fetch_all(&mut *tx)
        .await?;
    let keep: HashSet<&str> = rows.iter().map(RowId::row_id).collect();
    let deleted_count = existing_ids
        .iter()
        .filter(|id| !keep.contains(id.as_str()))
        .count();

    sqlx::query(&format!("DELETE FROM {table}"))
        .execute(&mut *tx)
        .await?;

    for chunk in rows.chunks(INSERT_CHUNK_SIZE) {
        insert_chunk(&mut tx, chunk).await?;
    }

    tx.commit().await?;
    Ok(SyncCounts {
        upserted_count: rows.len(),
        deleted_count,
    })
}

async fn fetch_rows<T>(pool: &SqlitePool, table: &str) -> Result<Vec<T>, StoreError>
where
    T: for<'r> sqlx::FromRow<'r, SqliteRow> + Send + Unpin,
{
    let rows = sqlx::query_as::<_, T>(&format!("SELECT * FROM {table}"))
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

async fn count_rows(pool: &SqlitePool, table: &str) -> Result<i64, StoreError> {
    let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
        .fetch_one(pool)
        .await?;
    Ok(count)
}

fn fuel_type_str(fuel_type: FuelType) -> &'static str {
    match fuel_type {
        FuelType::Petrol => "PETROL",
        FuelType::Diesel => "DIESEL",
    }
}

fn fuel_unit_str(fuel_unit: FuelUnit) -> &'static str {
    match fuel_unit {
        FuelUnit::Liters => "LITERS",
    }
}

fn interval_unit_str(unit: IntervalUnit) -> &'static str {
    match unit {
        IntervalUnit::Days => "DAYS",
        IntervalUnit::Months => "MONTHS",
        IntervalUnit::Years => "YEARS",
    }
}

fn interval_unit_from_str(value: String) -> Result<IntervalUnit, sqlx::Error> {
    match value.as_str() {
        "DAYS" => Ok(IntervalUnit::Days),
        "MONTHS" => Ok(IntervalUnit::Months),
        "YEARS" => Ok(IntervalUnit::Years),
        other => Err(sqlx::Error::Decode(
            format!("unknown interval_unit {other:?}").into(),
        )),
    }
}

fn fuel_type_from_str(value: String) -> Result<FuelType, sqlx::Error> {
    match value.as_str() {
        "PETROL" => Ok(FuelType::Petrol),
        "DIESEL" => Ok(FuelType::Diesel),
        other => Err(sqlx::Error::Decode(
            format!("unknown fuel_type {other:?}").into(),
        )),
    }
}

fn fuel_unit_from_str(value: String) -> Result<FuelUnit, sqlx::Error> {
    match value.as_str() {
        "LITERS" => Ok(FuelUnit::Liters),
        other => Err(sqlx::Error::Decode(
            format!("unknown fuel_unit {other:?}").into(),
        )),
    }
}

// The row structs live in the frozen `models.rs` (serde-only), so the sqlx
// row mapping is implemented here instead of via `FromRow` derives.
impl<'r> sqlx::FromRow<'r, SqliteRow> for Vehicle {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            plate_number: row.try_get("plate_number")?,
            brand: row.try_get("brand")?,
            model: row.try_get("model")?,
            year: row.try_get("year")?,
            fuel_type: fuel_type_from_str(row.try_get::<String, _>("fuel_type")?)?,
            fuel_unit: fuel_unit_from_str(row.try_get::<String, _>("fuel_unit")?)?,
            purchase_date: row.try_get("purchase_date")?,
            purchase_odometer: row.try_get("purchase_odometer")?,
            color: row.try_get("color")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, SqliteRow> for VehicleRefuel {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            vehicle_id: row.try_get("vehicle_id")?,
            date: row.try_get("date")?,
            unit_price: row.try_get("unit_price")?,
            liters: row.try_get("liters")?,
            total_price: row.try_get("total_price")?,
            tank_status: row.try_get("tank_status")?,
            place: row.try_get("place")?,
            odometer: row.try_get("odometer")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, SqliteRow> for VehicleServiceType {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            icon: row.try_get("icon")?,
            label: row.try_get("label")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, SqliteRow> for VehicleService {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            vehicle_id: row.try_get("vehicle_id")?,
            vehicle_service_type_id: row.try_get("vehicle_service_type_id")?,
            date: row.try_get("date")?,
            amount: row.try_get("amount")?,
            place: row.try_get("place")?,
            notes: row.try_get("notes")?,
            odometer: row.try_get("odometer")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, SqliteRow> for VehicleServiceReminder {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            vehicle_id: row.try_get("vehicle_id")?,
            vehicle_service_type_id: row.try_get("vehicle_service_type_id")?,
            every: row.try_get("every")?,
            interval_value: row.try_get("interval_value")?,
            interval_unit: row
                .try_get::<Option<String>, _>("interval_unit")?
                .map(interval_unit_from_str)
                .transpose()?,
            created_at: row.try_get("created_at")?,
        })
    }
}

async fn insert_vehicles(tx: &mut SqliteConnection, rows: &[Vehicle]) -> Result<(), sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "INSERT INTO vehicles (id, plate_number, brand, model, year, fuel_type, fuel_unit, \
         purchase_date, purchase_odometer, color) ",
    );
    qb.push_values(rows, |mut b, v| {
        b.push_bind(&v.id)
            .push_bind(&v.plate_number)
            .push_bind(&v.brand)
            .push_bind(&v.model)
            .push_bind(v.year)
            .push_bind(fuel_type_str(v.fuel_type))
            .push_bind(fuel_unit_str(v.fuel_unit))
            .push_bind(v.purchase_date)
            .push_bind(v.purchase_odometer)
            .push_bind(&v.color);
    });
    qb.build().execute(&mut *tx).await?;
    Ok(())
}

async fn insert_vehicle_refuels(
    tx: &mut SqliteConnection,
    rows: &[VehicleRefuel],
) -> Result<(), sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "INSERT INTO vehicle_refuels (id, vehicle_id, date, unit_price, liters, total_price, \
         tank_status, place, odometer) ",
    );
    qb.push_values(rows, |mut b, r| {
        b.push_bind(&r.id)
            .push_bind(&r.vehicle_id)
            .push_bind(r.date)
            .push_bind(r.unit_price)
            .push_bind(r.liters)
            .push_bind(r.total_price)
            .push_bind(r.tank_status)
            .push_bind(&r.place)
            .push_bind(r.odometer);
    });
    qb.build().execute(&mut *tx).await?;
    Ok(())
}

async fn insert_vehicle_service_types(
    tx: &mut SqliteConnection,
    rows: &[VehicleServiceType],
) -> Result<(), sqlx::Error> {
    let mut qb = QueryBuilder::new("INSERT INTO vehicle_service_types (id, icon, label) ");
    qb.push_values(rows, |mut b, t| {
        b.push_bind(&t.id).push_bind(&t.icon).push_bind(&t.label);
    });
    qb.build().execute(&mut *tx).await?;
    Ok(())
}

async fn insert_vehicle_services(
    tx: &mut SqliteConnection,
    rows: &[VehicleService],
) -> Result<(), sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "INSERT INTO vehicle_services (id, vehicle_id, vehicle_service_type_id, date, amount, \
         place, notes, odometer) ",
    );
    qb.push_values(rows, |mut b, s| {
        b.push_bind(&s.id)
            .push_bind(&s.vehicle_id)
            .push_bind(&s.vehicle_service_type_id)
            .push_bind(s.date)
            .push_bind(s.amount)
            .push_bind(&s.place)
            .push_bind(&s.notes)
            .push_bind(s.odometer);
    });
    qb.build().execute(&mut *tx).await?;
    Ok(())
}

async fn insert_vehicle_service_reminders(
    tx: &mut SqliteConnection,
    rows: &[VehicleServiceReminder],
) -> Result<(), sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "INSERT INTO vehicle_service_reminders (id, vehicle_id, vehicle_service_type_id, every, \
         interval_value, interval_unit, created_at) ",
    );
    qb.push_values(rows, |mut b, r| {
        b.push_bind(&r.id)
            .push_bind(&r.vehicle_id)
            .push_bind(&r.vehicle_service_type_id)
            .push_bind(r.every)
            .push_bind(r.interval_value)
            .push_bind(r.interval_unit.map(interval_unit_str))
            .push_bind(r.created_at);
    });
    qb.build().execute(&mut *tx).await?;
    Ok(())
}

#[async_trait]
impl Store for SqliteStore {
    async fn sync_vehicles(&self, rows: Vec<Vehicle>) -> Result<SyncCounts, StoreError> {
        sync_table(&self.pool, "vehicles", &rows, |tx, chunk| {
            Box::pin(insert_vehicles(tx, chunk))
        })
        .await
    }

    async fn fetch_vehicles(&self) -> Result<Vec<Vehicle>, StoreError> {
        fetch_rows(&self.pool, "vehicles").await
    }

    async fn count_vehicles(&self) -> Result<i64, StoreError> {
        count_rows(&self.pool, "vehicles").await
    }

    async fn sync_vehicle_refuels(
        &self,
        rows: Vec<VehicleRefuel>,
    ) -> Result<SyncCounts, StoreError> {
        sync_table(&self.pool, "vehicle_refuels", &rows, |tx, chunk| {
            Box::pin(insert_vehicle_refuels(tx, chunk))
        })
        .await
    }

    async fn fetch_vehicle_refuels(&self) -> Result<Vec<VehicleRefuel>, StoreError> {
        fetch_rows(&self.pool, "vehicle_refuels").await
    }

    async fn count_vehicle_refuels(&self) -> Result<i64, StoreError> {
        count_rows(&self.pool, "vehicle_refuels").await
    }

    async fn sync_vehicle_service_types(
        &self,
        rows: Vec<VehicleServiceType>,
    ) -> Result<SyncCounts, StoreError> {
        sync_table(&self.pool, "vehicle_service_types", &rows, |tx, chunk| {
            Box::pin(insert_vehicle_service_types(tx, chunk))
        })
        .await
    }

    async fn fetch_vehicle_service_types(&self) -> Result<Vec<VehicleServiceType>, StoreError> {
        fetch_rows(&self.pool, "vehicle_service_types").await
    }

    async fn count_vehicle_service_types(&self) -> Result<i64, StoreError> {
        count_rows(&self.pool, "vehicle_service_types").await
    }

    async fn sync_vehicle_services(
        &self,
        rows: Vec<VehicleService>,
    ) -> Result<SyncCounts, StoreError> {
        sync_table(&self.pool, "vehicle_services", &rows, |tx, chunk| {
            Box::pin(insert_vehicle_services(tx, chunk))
        })
        .await
    }

    async fn fetch_vehicle_services(&self) -> Result<Vec<VehicleService>, StoreError> {
        fetch_rows(&self.pool, "vehicle_services").await
    }

    async fn count_vehicle_services(&self) -> Result<i64, StoreError> {
        count_rows(&self.pool, "vehicle_services").await
    }

    async fn sync_vehicle_service_reminders(
        &self,
        rows: Vec<VehicleServiceReminder>,
    ) -> Result<SyncCounts, StoreError> {
        sync_table(
            &self.pool,
            "vehicle_service_reminders",
            &rows,
            |tx, chunk| Box::pin(insert_vehicle_service_reminders(tx, chunk)),
        )
        .await
    }

    async fn fetch_vehicle_service_reminders(
        &self,
    ) -> Result<Vec<VehicleServiceReminder>, StoreError> {
        fetch_rows(&self.pool, "vehicle_service_reminders").await
    }

    async fn count_vehicle_service_reminders(&self) -> Result<i64, StoreError> {
        count_rows(&self.pool, "vehicle_service_reminders").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In-memory store with migrations applied. IMPORTANT: exactly one
    /// connection — every extra connection to ":memory:" would get its own
    /// private, empty database.
    async fn memory_store() -> SqliteStore {
        let options = SqliteConnectOptions::new()
            .filename(":memory:")
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .expect("connect in-memory sqlite");
        sqlx::migrate!("./src/store/migrations")
            .run(&pool)
            .await
            .expect("run migrations");
        SqliteStore { pool }
    }

    fn vehicle(id: &str, plate_number: &str) -> Vehicle {
        Vehicle {
            id: id.to_owned(),
            plate_number: plate_number.to_owned(),
            brand: "Fiat".to_owned(),
            model: "Panda".to_owned(),
            year: 2020,
            fuel_type: FuelType::Petrol,
            fuel_unit: FuelUnit::Liters,
            purchase_date: Some(18_262),
            purchase_odometer: Some(15_000),
            color: "#4CAF50".to_owned(),
        }
    }

    fn refuel(id: &str, vehicle_id: &str, date: i64) -> VehicleRefuel {
        VehicleRefuel {
            id: id.to_owned(),
            vehicle_id: vehicle_id.to_owned(),
            date,
            unit_price: 1.859,
            liters: 42.5,
            total_price: 79.0075,
            tank_status: Some(80),
            place: Some("Shell".to_owned()),
            odometer: Some(12_345),
        }
    }

    fn service_type(id: &str, label: &str) -> VehicleServiceType {
        VehicleServiceType {
            id: id.to_owned(),
            icon: "oil".to_owned(),
            label: label.to_owned(),
        }
    }

    fn service(id: &str, vehicle_id: &str, date: i64) -> VehicleService {
        VehicleService {
            id: id.to_owned(),
            vehicle_id: vehicle_id.to_owned(),
            vehicle_service_type_id: "type-1".to_owned(),
            date,
            amount: 120.5,
            place: Some("Officina".to_owned()),
            notes: Some("cambio olio".to_owned()),
            odometer: Some(30_000),
        }
    }

    /// Km-only reminder (the only shape v6 could express).
    fn reminder(id: &str, vehicle_id: &str, every: i64) -> VehicleServiceReminder {
        VehicleServiceReminder {
            id: id.to_owned(),
            vehicle_id: vehicle_id.to_owned(),
            vehicle_service_type_id: "type-1".to_owned(),
            every: Some(every),
            interval_value: None,
            interval_unit: None,
            created_at: None,
        }
    }

    fn time_reminder(id: &str, value: i64, unit: IntervalUnit) -> VehicleServiceReminder {
        VehicleServiceReminder {
            every: None,
            interval_value: Some(value),
            interval_unit: Some(unit),
            created_at: Some(20_816),
            ..reminder(id, "v1", 0)
        }
    }

    #[tokio::test]
    async fn sync_vehicles_replaces_table_and_counts_only_removed_ids() {
        let store = memory_store().await;
        store
            .sync_vehicles(vec![
                vehicle("keep", "AA000AA"),
                vehicle("drop-1", "BB111BB"),
                vehicle("drop-2", "CC222CC"),
            ])
            .await
            .unwrap();

        let counts = store
            .sync_vehicles(vec![vehicle("keep", "AA000AA"), vehicle("new", "DD333DD")])
            .await
            .unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 2,
                deleted_count: 2,
            }
        );
        let mut fetched = store.fetch_vehicles().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![vehicle("keep", "AA000AA"), vehicle("new", "DD333DD")]
        );
    }

    #[tokio::test]
    async fn sync_vehicles_with_empty_payload_wipes_table() {
        let store = memory_store().await;
        store
            .sync_vehicles(vec![vehicle("a", "AA000AA"), vehicle("b", "BB111BB")])
            .await
            .unwrap();

        let counts = store.sync_vehicles(Vec::new()).await.unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 0,
                deleted_count: 2,
            }
        );
        assert!(store.fetch_vehicles().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn sync_vehicle_refuels_replaces_table_and_counts_only_removed_ids() {
        let store = memory_store().await;
        store
            .sync_vehicle_refuels(vec![
                refuel("keep", "v1", 19_723),
                refuel("drop", "v1", 19_724),
            ])
            .await
            .unwrap();

        let counts = store
            .sync_vehicle_refuels(vec![
                refuel("keep", "v1", 19_723),
                refuel("new", "v2", 19_725),
            ])
            .await
            .unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 2,
                deleted_count: 1,
            }
        );
        let mut fetched = store.fetch_vehicle_refuels().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![refuel("keep", "v1", 19_723), refuel("new", "v2", 19_725)]
        );
    }

    #[tokio::test]
    async fn sync_vehicle_service_types_replaces_table_and_counts_only_removed_ids() {
        let store = memory_store().await;
        store
            .sync_vehicle_service_types(vec![
                service_type("keep", "Tagliando"),
                service_type("drop", "Gomme"),
            ])
            .await
            .unwrap();

        let counts = store
            .sync_vehicle_service_types(vec![
                service_type("keep", "Tagliando"),
                service_type("new", "Freni"),
            ])
            .await
            .unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 2,
                deleted_count: 1,
            }
        );
        let mut fetched = store.fetch_vehicle_service_types().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![
                service_type("keep", "Tagliando"),
                service_type("new", "Freni")
            ]
        );
    }

    #[tokio::test]
    async fn sync_vehicle_services_replaces_table_and_counts_only_removed_ids() {
        let store = memory_store().await;
        store
            .sync_vehicle_services(vec![
                service("keep", "v1", 19_723),
                service("drop", "v1", 19_724),
            ])
            .await
            .unwrap();

        let counts = store
            .sync_vehicle_services(vec![
                service("keep", "v1", 19_723),
                service("new", "v2", 19_725),
            ])
            .await
            .unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 2,
                deleted_count: 1,
            }
        );
        let mut fetched = store.fetch_vehicle_services().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![service("keep", "v1", 19_723), service("new", "v2", 19_725)]
        );
    }

    #[tokio::test]
    async fn sync_vehicle_service_reminders_replaces_table_and_counts_only_removed_ids() {
        let store = memory_store().await;
        store
            .sync_vehicle_service_reminders(vec![
                reminder("keep", "v1", 10_000),
                reminder("drop", "v1", 365),
            ])
            .await
            .unwrap();

        let counts = store
            .sync_vehicle_service_reminders(vec![
                reminder("keep", "v1", 10_000),
                reminder("new", "v2", 180),
            ])
            .await
            .unwrap();

        assert_eq!(
            counts,
            SyncCounts {
                upserted_count: 2,
                deleted_count: 1,
            }
        );
        let mut fetched = store.fetch_vehicle_service_reminders().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![reminder("keep", "v1", 10_000), reminder("new", "v2", 180)]
        );
    }

    #[tokio::test]
    async fn sync_vehicles_rolls_back_on_duplicate_primary_key() {
        let store = memory_store().await;
        let original = vehicle("keep", "AA000AA");
        store.sync_vehicles(vec![original.clone()]).await.unwrap();

        // Rows built directly, bypassing validation: same id twice. The
        // second insert violates the PK and must roll back the whole sync.
        let result = store
            .sync_vehicles(vec![vehicle("dup", "BB111BB"), vehicle("dup", "CC222CC")])
            .await;

        assert!(result.is_err());
        assert_eq!(store.fetch_vehicles().await.unwrap(), vec![original]);
    }

    #[tokio::test]
    async fn sync_vehicle_refuels_rolls_back_when_a_later_chunk_row_fails() {
        let store = memory_store().await;
        let original = refuel("old", "v1", 19_723);
        store
            .sync_vehicle_refuels(vec![original.clone()])
            .await
            .unwrap();
        // Force a failure on the second inserted row, after the first one
        // already succeeded inside the same transaction.
        sqlx::query(
            "CREATE TRIGGER reject_bad_refuel BEFORE INSERT ON vehicle_refuels \
             WHEN NEW.id = 'bad' BEGIN SELECT RAISE(ABORT, 'rejected'); END",
        )
        .execute(&store.pool)
        .await
        .unwrap();

        let result = store
            .sync_vehicle_refuels(vec![
                refuel("good", "v1", 19_724),
                refuel("bad", "v1", 19_725),
            ])
            .await;

        assert!(result.is_err());
        assert_eq!(store.fetch_vehicle_refuels().await.unwrap(), vec![original]);
    }

    #[tokio::test]
    async fn sync_vehicles_rejects_duplicate_plate_number() {
        let store = memory_store().await;
        let original = vehicle("keep", "AA000AA");
        store.sync_vehicles(vec![original.clone()]).await.unwrap();

        let result = store
            .sync_vehicles(vec![vehicle("x", "ZZ999ZZ"), vehicle("y", "ZZ999ZZ")])
            .await;

        assert!(result.is_err());
        assert_eq!(store.fetch_vehicles().await.unwrap(), vec![original]);
    }

    #[tokio::test]
    async fn vehicle_round_trips_all_fields_including_nulls() {
        let store = memory_store().await;
        let mut full = vehicle("full", "AA000AA");
        full.fuel_type = FuelType::Diesel;
        full.year = 1999;
        full.purchase_date = Some(-1); // epoch-day integers, incl. negative
        full.purchase_odometer = Some(0);
        full.color = "#FF0000".to_owned();
        let mut nulls = vehicle("nulls", "BB111BB");
        nulls.purchase_date = None;
        nulls.purchase_odometer = None;

        store
            .sync_vehicles(vec![full.clone(), nulls.clone()])
            .await
            .unwrap();

        let mut fetched = store.fetch_vehicles().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(fetched, vec![full, nulls]);
    }

    #[tokio::test]
    async fn vehicle_refuel_round_trips_all_fields_including_nulls() {
        let store = memory_store().await;
        let full = refuel("full", "v1", 19_723);
        let mut nulls = refuel("nulls", "v1", -1);
        nulls.tank_status = None;
        nulls.place = None;
        nulls.odometer = None;

        store
            .sync_vehicle_refuels(vec![full.clone(), nulls.clone()])
            .await
            .unwrap();

        let mut fetched = store.fetch_vehicle_refuels().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(fetched, vec![full, nulls]);
    }

    #[tokio::test]
    async fn vehicle_service_type_round_trips_all_fields() {
        let store = memory_store().await;
        let row = service_type("t1", "Cambio olio");

        store
            .sync_vehicle_service_types(vec![row.clone()])
            .await
            .unwrap();

        assert_eq!(
            store.fetch_vehicle_service_types().await.unwrap(),
            vec![row]
        );
    }

    #[tokio::test]
    async fn vehicle_service_round_trips_all_fields_including_nulls() {
        let store = memory_store().await;
        let full = service("full", "v1", 19_723);
        let mut nulls = service("nulls", "v1", 0);
        nulls.place = None;
        nulls.notes = None;
        nulls.odometer = None;

        store
            .sync_vehicle_services(vec![full.clone(), nulls.clone()])
            .await
            .unwrap();

        let mut fetched = store.fetch_vehicle_services().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(fetched, vec![full, nulls]);
    }

    #[tokio::test]
    async fn vehicle_service_reminder_round_trips_km_only_row() {
        let store = memory_store().await;
        let row = reminder("r1", "v1", 10_000);

        store
            .sync_vehicle_service_reminders(vec![row.clone()])
            .await
            .unwrap();

        assert_eq!(
            store.fetch_vehicle_service_reminders().await.unwrap(),
            vec![row]
        );
    }

    #[tokio::test]
    async fn vehicle_service_reminder_round_trips_every_interval_unit() {
        let store = memory_store().await;
        let rows = vec![
            time_reminder("r1", 180, IntervalUnit::Days),
            time_reminder("r2", 6, IntervalUnit::Months),
            time_reminder("r3", 2, IntervalUnit::Years),
        ];

        store
            .sync_vehicle_service_reminders(rows.clone())
            .await
            .unwrap();

        let mut fetched = store.fetch_vehicle_service_reminders().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(fetched, rows);
    }

    #[tokio::test]
    async fn vehicle_service_reminder_round_trips_km_and_time_cadence() {
        let store = memory_store().await;
        let row = VehicleServiceReminder {
            every: Some(15_000),
            ..time_reminder("r1", 1, IntervalUnit::Years)
        };

        store
            .sync_vehicle_service_reminders(vec![row.clone()])
            .await
            .unwrap();

        assert_eq!(
            store.fetch_vehicle_service_reminders().await.unwrap(),
            vec![row]
        );
    }

    #[tokio::test]
    async fn migration_000006_preserves_v6_reminders_with_null_new_columns() {
        // Bring a DB to the v6 schema through sqlx's own bookkeeping, using
        // only the migrations that predate 000006.
        let migrations_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/store/migrations");
        let v6_dir = std::env::temp_dir().join(format!(
            "mvba-migration-test-{}-{}",
            std::process::id(),
            line!()
        ));
        std::fs::create_dir_all(&v6_dir).unwrap();
        for entry in std::fs::read_dir(&migrations_dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if name.as_str() < "20261229000006" {
                std::fs::copy(&path, v6_dir.join(name)).unwrap();
            }
        }
        let options = SqliteConnectOptions::new()
            .filename(":memory:")
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        sqlx::migrate::Migrator::new(v6_dir.as_path())
            .await
            .unwrap()
            .run(&pool)
            .await
            .unwrap();
        std::fs::remove_dir_all(&v6_dir).unwrap();
        sqlx::query(
            "INSERT INTO vehicle_service_reminders (id, vehicle_id, vehicle_service_type_id, every) \
             VALUES ('r1', 'v1', 'type-1', 10000), ('r2', 'v2', 'type-1', 30000)",
        )
        .execute(&pool)
        .await
        .unwrap();

        sqlx::migrate!("./src/store/migrations")
            .run(&pool)
            .await
            .unwrap();

        let store = SqliteStore { pool };
        let mut fetched = store.fetch_vehicle_service_reminders().await.unwrap();
        fetched.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            fetched,
            vec![reminder("r1", "v1", 10_000), reminder("r2", "v2", 30_000)]
        );
    }

    #[tokio::test]
    async fn migration_000006_recreates_reminder_indexes() {
        let store = memory_store().await;

        let mut indexes: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master \
             WHERE type = 'index' AND tbl_name = 'vehicle_service_reminders' AND sql IS NOT NULL",
        )
        .fetch_all(&store.pool)
        .await
        .unwrap();
        indexes.sort();

        assert_eq!(
            indexes,
            vec![
                "vehicle_service_reminders_vehicle_id_index",
                "vehicle_service_reminders_vehicle_service_type_id_index",
            ]
        );
    }

    #[tokio::test]
    async fn sync_vehicles_inserts_payload_larger_than_one_chunk() {
        let store = memory_store().await;
        // 450 rows = 3 chunks (200 + 200 + 50); plates stay unique.
        let rows: Vec<Vehicle> = (0..450)
            .map(|i| vehicle(&format!("v{i:04}"), &format!("PL{i:04}")))
            .collect();

        let counts = store.sync_vehicles(rows).await.unwrap();

        assert_eq!(counts.upserted_count, 450);
        assert_eq!(store.count_vehicles().await.unwrap(), 450);
    }

    #[tokio::test]
    async fn count_methods_report_row_counts_for_all_tables() {
        let store = memory_store().await;
        store
            .sync_vehicles(vec![vehicle("a", "AA000AA"), vehicle("b", "BB111BB")])
            .await
            .unwrap();
        store
            .sync_vehicle_refuels(vec![
                refuel("r1", "a", 19_723),
                refuel("r2", "a", 19_724),
                refuel("r3", "b", 19_725),
            ])
            .await
            .unwrap();
        store
            .sync_vehicle_service_types(vec![service_type("t1", "Tagliando")])
            .await
            .unwrap();
        store
            .sync_vehicle_services(vec![service("s1", "a", 19_723), service("s2", "b", 19_724)])
            .await
            .unwrap();
        store
            .sync_vehicle_service_reminders(vec![reminder("m1", "a", 10_000)])
            .await
            .unwrap();

        assert_eq!(store.count_vehicles().await.unwrap(), 2);
        assert_eq!(store.count_vehicle_refuels().await.unwrap(), 3);
        assert_eq!(store.count_vehicle_service_types().await.unwrap(), 1);
        assert_eq!(store.count_vehicle_services().await.unwrap(), 2);
        assert_eq!(store.count_vehicle_service_reminders().await.unwrap(), 1);
    }

    #[tokio::test]
    async fn vehicles_color_defaults_to_green_when_omitted() {
        let store = memory_store().await;
        sqlx::query(
            "INSERT INTO vehicles (id, plate_number, brand, model, year, fuel_type, fuel_unit) \
             VALUES ('v1', 'AA000AA', 'Fiat', 'Panda', 2020, 'PETROL', 'LITERS')",
        )
        .execute(&store.pool)
        .await
        .unwrap();

        let fetched = store.fetch_vehicles().await.unwrap();

        assert_eq!(fetched[0].color, "#4CAF50");
    }

    #[tokio::test]
    async fn connect_creates_parent_directory_and_runs_migrations() {
        let dir = std::env::temp_dir().join(format!(
            "mvba-store-test-{}-{}",
            std::process::id(),
            line!()
        ));
        let db_path = dir.join("nested").join("database.sqlite");
        let path_str = db_path.to_str().unwrap().to_owned();

        let store = SqliteStore::connect(&path_str).await.unwrap();
        store
            .sync_vehicles(vec![vehicle("v1", "AA000AA")])
            .await
            .unwrap();

        assert!(db_path.exists());
        assert_eq!(store.count_vehicles().await.unwrap(), 1);
        store.pool.close().await;
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
