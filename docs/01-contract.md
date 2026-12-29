# 01 — Frozen contract (Phase 0)

Shared brief for the Phase 1 parallel agents (A: store, B: validation,
C: middleware+ping, D: handlers). Everything here is **frozen**: if an
interface turns out wrong, **stop and report** — the integrator resolves it
in Phase 2. Sources of truth, in order: wire contract
(`~/www/my_vehicles/docs/03-backup-settings-i18n.md` §1), Go reference
(`~/Downloads/my-vehicles-an-backup-agent-v2`), Flutter client.

## Decisions (Phase 0.5, resolved)

1. **Database: SQLite-only for v1**, via `sqlx` 0.8 (async, `runtime-tokio`,
   `migrate`). Default file `storage/database/database.sqlite`, overridable
   with `DB_DATABASE`. Postgres/MySQL parity is a later phase; the `Store`
   trait keeps a future impl additive.
2. **Config: env vars only** — `API_KEY` (default `""`), `APP_HOST`
   (default `0.0.0.0`), `APP_PORT` (default `3000`), `DB_DATABASE` (default
   `storage/database/database.sqlite`), `ALLOWED_HOST` (default `""` =
   disabled). **The schema version is hardcoded in
   code** (`config::SCHEMA_VERSION = "6"`), never read from env — matches the
   Go `config/backup.go` and the user's explicit requirement.
   `ALLOWED_HOST` is a full URL (e.g. `https://backup.my-vehicles.com`); its
   host[:port] is parsed once at startup into `config::AllowedHost`. An
   unparseable value aborts startup (never silently disables the gate).
3. **Store behind a trait from day one** (`store::Store`, dyn-compatible via
   `async-trait`), so multi-DB later is additive.
4. **Logging:** `tracing` + `tracing-subscriber` (env-filter, default `info`)
   plus actix `Logger` for request logs. Internal errors are logged with
   `tracing::error!` inside `ApiError::error_response`, never leaked.
5. **Dependencies added in Phase 0:** `sqlx`, `serde`, `serde_json`, `tokio`,
   `chrono` (clock only), `subtle`, `tracing`, `tracing-subscriber`,
   `async-trait` (needed for the dyn `Store` trait), `thiserror` (error
   derives, per the `rust-best-practices` skill). Crate lints configured in
   `Cargo.toml` (`[lints.clippy] all = deny`).

## Route table (unprefixed, bind `0.0.0.0:3000` by default)

"Host gate" = the `ALLOWED_HOST` check (only when that env var is set; it is
disabled by default). `/healthcheck` is always exempt so the Docker
healthcheck (which hits `localhost:3000`) keeps working.

| Method | Path | Host gate | API key | Version gate | Handler |
|---|---|---|---|---|---|
| GET | `/healthcheck` | no | no | no | `handlers::ping::healthcheck` |
| GET | `/ping` | yes | no | yes (query) | `handlers::ping::ping` |
| GET | `/dashboard/stats` | yes | yes | yes (query) | `handlers::dashboard::stats` |
| POST | `/backup/vehicles` | yes | yes | yes (body) | `handlers::backup::post_vehicles` |
| GET | `/backup/vehicles` | yes | yes | yes (query) | `handlers::backup::get_vehicles` |
| POST | `/backup/vehicle_refuels` | yes | yes | yes (body) | `post_vehicle_refuels` |
| GET | `/backup/vehicle_refuels` | yes | yes | yes (query) | `get_vehicle_refuels` |
| POST | `/backup/vehicle_service_types` | yes | yes | yes (body) | `post_vehicle_service_types` |
| GET | `/backup/vehicle_service_types` | yes | yes | yes (query) | `get_vehicle_service_types` |
| POST | `/backup/vehicle_services` | yes | yes | yes (body) | `post_vehicle_services` |
| GET | `/backup/vehicle_services` | yes | yes | yes (query) | `get_vehicle_services` |
| POST | `/backup/vehicle_service_reminders` | yes | yes | yes (body) | `post_vehicle_service_reminders` |
| GET | `/backup/vehicle_service_reminders` | yes | yes | yes (query) | `get_vehicle_service_reminders` |

Middleware wiring (Phase 2, **implemented in `src/lib.rs::configure_app`**,
shared by `main.rs` and `tests/contract.rs`): `/healthcheck` registered bare;
`/ping` a `web::resource` wrapped with `.wrap(from_fn(schema_version))
.wrap(from_fn(allowed_host))`; `/dashboard/stats` a wrapped `web::resource`
and `/backup/*` a wrapped `web::scope("/backup")`, both with
`.wrap(from_fn(schema_version)).wrap(from_fn(api_key))
.wrap(from_fn(allowed_host))` — the last `.wrap` runs first, so the order is
host → key → version (Go group order for key/version). `Logger::default()` is
applied by the callers, not inside `configure_app` (it changes the response
body type). `web::PayloadConfig::new(usize::MAX)`: Go reads the body without a
size limit (actix's 256 KB default would reject real backups).

## Exact response bodies

- **GET /healthcheck** → 200 `{"status":"ok"}` (JSON, not plain text — Go
  `health_controller.go`).
- **GET /ping** → 200
  `{"status":"ok","schema_version":"6","timestamp":"2026-12-27T10:00:00.000Z"}`.
  Timestamp: UTC, ISO-8601, **millisecond precision, literal `Z`**
  (chrono format `%Y-%m-%dT%H:%M:%S%.3fZ`).
- **GET /dashboard/stats** → 200
  `{"data":{"vehicles":n,"refuels":n,"services":n,"service_types":n,"service_reminders":n}}`
  (all integers; note the short keys `refuels`, `services`).
- **POST /backup/{table}** → **201** `{"upserted_count":N,"deleted_count":M}`.
  `upserted_count` = payload row count; `deleted_count` = pre-existing rows
  whose id is not in the payload. Empty payload wipes the table (201, 0/old).
- **GET /backup/{table}** → 200 `{"version":"<query version verbatim>","data":[rows]}`.
  Rows serialize with **nulls included** for optional fields (Go models have
  no `omitempty`); field order as in `models.rs`.

## Exact error bodies

| Status | Body | When |
|---|---|---|
| 400 | `{"error":"invalid_body"}` | request body unreadable (middleware POST peek or handler read) |
| 400 | `{"error":"invalid request body: <detail>"}` | envelope decode failure (unknown top-level key, bad JSON, wrong types) or row→model type mismatch |
| 400 | `{"error":"data[{i}]: unknown field \"{key}\""}` | unknown row field |
| 400 | `{"error":"data[{i}]: \"{name}\" is required"}` | required field missing or null |
| 400 | `{"error":"data[{i}]: \"{name}\" must be one of [PETROL DIESEL]"` | enum mismatch (Go `%v`: space-separated, brackets; `[LITERS]` for fuel_unit) |
| 400 | `{"error":"duplicate id \"{id}\" in payload"}` | duplicate id |
| 401 | `{"error":"unauthorized"}` | missing/wrong `x-api-key`, **or server key unset** |
| 403 | `{"error":"forbidden"}` | `ALLOWED_HOST` set and the request `Host` header does not match it (checked before the API key) |
| 409 | `{"error":"version_mismatch","expected":"6","received":"<x>"}` | version mismatch; `received` = `""` when absent/unparseable |
| 500 | `{"error":"internal_error"}` | store failure (real error logged, never leaked) |

Validation order (Go `postTable`): envelope decode → per-row checks (unknown
keys first, then required/enum in spec field order) → duplicate-id → type
conversion (`rows_into`) → store. First violation wins.

## Parity corner cases (verified against the Go code)

- **POST version comes from the body only**, never the query. GET from the
  query only. A non-string body `version` (e.g. `6` as number) fails the
  middleware peek → `received:""` → 409 (not 400).
- **`data` omitted or `null`** in the envelope behaves as an empty list:
  the table is wiped, 201 `{"upserted_count":0,...}` (Go decodes both to a
  nil slice). Only `version` and `data` top-level keys are allowed.
- **Required = present AND non-null**; JSON type correctness is checked
  later (`rows_into`). Empty strings pass the required check.
- Optional fields accept **omitted or null** on input; GET output emits
  `null` (no skipping).
- **Unset `API_KEY` rejects every protected route** (401) — do not "fail open".
- `/ping` ignores `x-api-key` entirely (clients always send it).
- GET table echoes the request's `version` string verbatim (it equals "6"
  post-gate, but echo, don't hardcode).
- Sync is **one transaction per table**; no cross-table atomicity (client
  posts 5 tables sequentially, fail-fast).
- No FK constraints; `vehicles.plate_number` UNIQUE; `vehicles.color`
  default `'#4CAF50'`; PK `id` varchar(36) on all tables.
- Out of scope v1: `attachments` table, Goravel web welcome page,
  sessions/queues/mail/telemetry.

## Frozen interfaces (Phase 0 skeleton compiles; stubs are `todo!()`)

### `src/models.rs` (shared, frozen)

Serde row structs, snake_case, `deny_unknown_fields`, `#[serde(default)]`
on every `Option` field. Types: ids/strings `String`; `year`, `every`,
`tank_status`, all epoch-day dates and odometers `i64` (`Option<i64>` where
nullable); prices/amounts `f64`. Enums:

```rust
pub enum FuelType { Petrol /* "PETROL" */, Diesel /* "DIESEL" */ }
pub enum FuelUnit { Liters /* "LITERS" */ }
```

Structs: `Vehicle`, `VehicleRefuel`, `VehicleServiceType`, `VehicleService`,
`VehicleServiceReminder` — exact fields per wire contract §1.3 (see file).

### `src/error.rs` (Agent C owns; mapping frozen)

```rust
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
pub enum ApiError {
    BadRequest(String),                                  // 400 {"error": msg}
    InvalidBody,                                         // 400 invalid_body
    Unauthorized,                                        // 401 unauthorized
    Forbidden,                                           // 403 forbidden (ALLOWED_HOST mismatch)
    VersionMismatch { expected: String, received: String }, // 409
    Internal(BoxError),                                  // 500 internal_error (logged)
}
impl ResponseError for ApiError { /* status_code + error_response */ }
impl From<StoreError> for ApiError { /* → Internal */ }
```

### `src/config.rs` (Agent C owns; shape frozen)

```rust
pub const SCHEMA_VERSION: &str = "6";   // hardcoded, never from env
pub struct Config {
    pub api_key: String, pub host: String, pub port: u16, pub db_path: String,
    pub allowed_host: Option<AllowedHost>,   // None = ALLOWED_HOST unset/empty
}
impl Config { pub fn from_env() -> Self; pub fn bind_addr(&self) -> String; }

// Parsed from ALLOWED_HOST (full URL). host is lowercased; port is the
// explicit port or the scheme default (https→443, http→80).
pub struct AllowedHost { /* host: String, port: u16 */ }
impl AllowedHost {
    pub fn parse(value: &str) -> Option<Self>;   // None = invalid URL
    pub fn matches(&self, host_header: &str) -> bool;
}
```

### `src/store/mod.rs` (shared trait, frozen; Agent A implements)

```rust
pub struct SyncCounts { pub upserted_count: usize, pub deleted_count: usize }
pub struct StoreError(pub Box<dyn std::error::Error + Send + Sync>); // From<sqlx::Error>

#[async_trait]
pub trait Store: Send + Sync {
    async fn sync_vehicles(&self, rows: Vec<Vehicle>) -> Result<SyncCounts, StoreError>;
    async fn fetch_vehicles(&self) -> Result<Vec<Vehicle>, StoreError>;
    async fn count_vehicles(&self) -> Result<i64, StoreError>;
    // … same triple for vehicle_refuels, vehicle_service_types,
    //    vehicle_services, vehicle_service_reminders (15 methods total)
}
```

Per-table methods (not generic) keep the trait dyn-compatible:
handlers take `web::Data<Arc<dyn Store>>`. Agent D mocks this trait;
Agent A's `SqliteStore { pub pool: SqlitePool }` implements it
(`SqliteStore::connect(path) -> Result<Self, StoreError>` runs migrations).

**Schema (Agent A, mirrors Go migrations):**

| Table | Columns (SQLite types) | Constraints/indexes |
|---|---|---|
| `vehicles` | id TEXT PK, plate_number TEXT NOT NULL, brand TEXT NOT NULL, model TEXT NOT NULL, year INTEGER NOT NULL, fuel_type TEXT NOT NULL, fuel_unit TEXT NOT NULL, purchase_date INTEGER NULL, purchase_odometer INTEGER NULL, color TEXT NOT NULL DEFAULT '#4CAF50' | UNIQUE(plate_number) |
| `vehicle_service_types` | id TEXT PK, icon TEXT NOT NULL, label TEXT NOT NULL | — |
| `vehicle_refuels` | id TEXT PK, vehicle_id TEXT NOT NULL, date INTEGER NOT NULL, unit_price REAL NOT NULL, liters REAL NOT NULL, total_price REAL NOT NULL, tank_status INTEGER NULL, place TEXT NULL, odometer INTEGER NULL | INDEX(vehicle_id), INDEX(date) |
| `vehicle_services` | id TEXT PK, vehicle_id TEXT NOT NULL, vehicle_service_type_id TEXT NOT NULL, date INTEGER NOT NULL, amount REAL NOT NULL, place TEXT NULL, notes TEXT NULL, odometer INTEGER NULL | INDEX(vehicle_id), INDEX(vehicle_service_type_id), INDEX(date) |
| `vehicle_service_reminders` | id TEXT PK, vehicle_id TEXT NOT NULL, vehicle_service_type_id TEXT NOT NULL, every INTEGER NOT NULL | INDEX(vehicle_id), INDEX(vehicle_service_type_id) |

No FK constraints (parity). Migration order as Go: vehicles,
vehicle_service_types, vehicle_refuels, vehicle_services,
vehicle_service_reminders. `sync_*`: one transaction, compute
`deleted_count` from existing ids not in payload, delete-all + chunked
insert-all (**chunk ≤ 200 rows**, SQLite bind-variable ceiling).

### `src/validation/` (Agent B owns; signatures frozen)

```rust
// envelope.rs
pub type Row = serde_json::Map<String, serde_json::Value>;
pub struct Envelope { pub version: String, pub data: Vec<Row> }
pub fn decode_envelope(body: &[u8]) -> Result<Envelope, ApiError>;
pub fn rows_into<T: serde::de::DeserializeOwned>(rows: Vec<Row>) -> Result<Vec<T>, ApiError>;

// specs.rs
pub struct FieldSpec { pub name: &'static str, pub required: bool, pub enum_values: &'static [&'static str] }
pub struct TableSpec { pub fields: &'static [FieldSpec] }
pub static VEHICLE_SPEC: TableSpec;               // + VEHICLE_REFUEL_SPEC,
                                                  // VEHICLE_SERVICE_TYPE_SPEC,
                                                  // VEHICLE_SERVICE_SPEC,
                                                  // VEHICLE_SERVICE_REMINDER_SPEC
pub fn validate_rows(rows: &[Row], spec: &TableSpec) -> Result<(), ApiError>;
pub fn duplicate_id(rows: &[Row]) -> Option<String>;
```

Specs already populated in the skeleton (mirror `backup_specs.go`).
`decode_envelope` must treat missing/null `data` as empty (parity note above).

### `src/middleware/` (Agent C owns; signatures frozen)

```rust
// api_key.rs / version.rs / allowed_host.rs — use with actix_web::middleware::from_fn
pub async fn api_key(req: ServiceRequest, next: Next<BoxBody>)
    -> Result<ServiceResponse<BoxBody>, actix_web::Error>;
pub async fn schema_version(req: ServiceRequest, next: Next<BoxBody>)
    -> Result<ServiceResponse<BoxBody>, actix_web::Error>;
pub async fn allowed_host(req: ServiceRequest, next: Next<BoxBody>)
    -> Result<ServiceResponse<BoxBody>, actix_web::Error>;
```

Config via `req.app_data::<web::Data<Config>>()`. Version gate: GET query /
POST body-peek (buffer payload once, restore with `req.set_payload`);
expected = `config::SCHEMA_VERSION`. Key gate: `subtle::ConstantTimeCompare`
equivalent (`subtle::ConstantTimeEq` on bytes); unset key → always 401.
Host gate: when `config.allowed_host` is `Some`, the request `Host` header
must match (case-insensitive host; explicit port must equal the configured
port, a bare host matches only port 80/443); mismatch/absent/non-UTF-8 → 403.
`None` (unset/empty `ALLOWED_HOST`) disables the gate. The `Host` header is
client-controlled — defense in depth, not authentication.

### `src/handlers/` (C: ping.rs; D: backup.rs, dashboard.rs; signatures frozen)

```rust
// ping.rs
#[get("/healthcheck")] pub async fn healthcheck() -> HttpResponse; // implemented
// Phase 2: plain handler (no route macro) so configure_app can wrap its
// resource with the version gate alone.
pub async fn ping() -> Result<HttpResponse, ApiError>;

// dashboard.rs
pub async fn stats(store: web::Data<Arc<dyn Store>>) -> Result<HttpResponse, ApiError>;

// backup.rs — 10 handlers, same two shapes:
#[derive(Deserialize)] pub struct VersionQuery { pub version: String }
pub async fn post_vehicles(store: web::Data<Arc<dyn Store>>, body: web::Bytes)
    -> Result<HttpResponse, ApiError>;
pub async fn get_vehicles(store: web::Data<Arc<dyn Store>>, query: web::Query<VersionQuery>)
    -> Result<HttpResponse, ApiError>;
// … post_/get_ × vehicle_refuels, vehicle_service_types, vehicle_services,
//    vehicle_service_reminders
```

Routes are fixed paths (no `{table}` path param) — register each handler
explicitly in Phase 2. POST handlers read the raw `web::Bytes` (the version
middleware already buffered/restored the payload) and run the validation
pipeline themselves.

## File ownership (Phase 1)

| Agent | Owns | Must not touch |
|---|---|---|
| A | `src/store/**`, `src/migrations/**` (if separate) | everything else |
| B | `src/validation/**`, `src/models.rs` | everything else |
| C | `src/middleware/**`, `src/handlers/ping.rs`, `src/config.rs`, `src/error.rs` | everything else |
| D | `src/handlers/backup.rs`, `src/handlers/dashboard.rs` | everything else |

Shared/frozen: `main.rs`, `Cargo.toml`, `store/mod.rs` trait, this doc.
`#![expect(dead_code)]` in `main.rs` was a Phase 0 scaffold aid — **removed
in Phase 2** (the surfaced warnings were fixed with per-table row-passthrough
tests, not suppressions). Every agent: load the `actix-web` skill first (and
follow the `rust-best-practices` skill); unit-test own code; `cargo check` /
`clippy --all-targets --all-features --locked -- -D warnings` / `fmt` /
`test` before reporting done; no commits unless asked.

## Phase 2 integration notes (2026-12-28, Gate 2 passed)

- The crate is now **lib + binary**: `src/lib.rs` exposes the modules and
  `configure_app(config: web::Data<Config>, store: web::Data<Arc<dyn Store>>)`.
  `main.rs` only does env config, tracing init, `SqliteStore::connect`
  (migrations) and `HttpServer`; `tests/contract.rs` builds the same app.
- `ping` lost its `#[get("/ping")]` macro (a macro service cannot be wrapped
  per-resource); it is registered as a plain handler on a wrapped resource.
  `healthcheck` keeps its macro and is registered bare.
- Two `web::scope("")` do NOT work for grouping: an empty prefix matches
  every path and the first scope swallows requests destined for later ones
  (404). Use real prefixes (`/backup`) or per-resource `.wrap`.
- Contract suite: 36 tests in `tests/contract.rs` (13 Go feature-test
  replicas + §1.5/§1.6 sequences + parity corners), one real temp SQLite per
  test, removed on drop. Total: 223 tests green.

## Post-contract addition: `ALLOWED_HOST` host gate (2026-12-29)

Added after the Phase 0 freeze at the user's request (an extra security
layer, not part of the Go parity contract). Summary:

- New env var `ALLOWED_HOST` (full URL, e.g. `https://backup.my-vehicles.com`).
  Unset/empty disables the check; an invalid value aborts startup.
- New middleware `middleware::allowed_host` compares the request `Host`
  header against the configured host[:port]. Runs **before** the API key on
  `/ping`, `/dashboard/stats` and `/backup/*`; `/healthcheck` stays exempt.
- New error `ApiError::Forbidden` → 403 `{"error":"forbidden"}`.
- The `Host` header carries no scheme and is client-controlled: this blocks
  casual direct-IP access behind a reverse proxy but is **not**
  authentication (the API key remains the gate) and does not enforce TLS.
- Tests: `config` parse/match unit tests, `allowed_host` middleware unit
  tests, and 8 contract tests (`host_gate_*`). Total: 256 tests green.
