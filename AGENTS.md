# AGENTS.md — my_vehicles-backup-agent

Instructional context for AI agents working in this repository.

## Project Overview

`my_vehicles-backup-agent` is the self-hosted backup server of the **My Vehicles**
Flutter app: a single Rust binary on **actix-web 4** (edition 2024, Rust 1.85+) that
mirrors the app's five tables into one SQLite file (sqlx 0.8). It speaks a frozen wire
contract with the app; the README's API section and `tests/contract.rs` are its
reference.

- **Wire schema version: `"7"`** (`src/config.rs` `SCHEMA_VERSION`, hardcoded, never
  from env). Any other version → 409 `version_mismatch`; there is no compatibility
  with `"6"`. Changing it is a breaking change that app and server ship together.
- **Tables:** `vehicles`, `vehicle_refuels`, `vehicle_service_types`,
  `vehicle_services`, `vehicle_service_reminders`. Each POST `/backup/{table}`
  replaces the whole table in one transaction; GET returns it all.
- **Reminder cadence (schema 7):** `every` (km), `interval_value` + `interval_unit`
  (`DAYS`/`MONTHS`/`YEARS`) and `created_at` (epoch-day) are all nullable. A row needs
  `every` and/or the interval pair, and the pair is both set or both null. In v6
  `every` was always km (the "km or days" comment in migration 000005 is wrong).
  The server checks shape only (types, enums, cross-field rules); value ranges are
  the app's job.

## Repository Layout

```
src/
├── main.rs, lib.rs        # entry point; `configure_app` wires routes + middleware
├── config.rs              # env config + SCHEMA_VERSION
├── models.rs              # serde row models (snake_case, epoch-day ints, Option = nullable)
├── error.rs               # ApiError → exact status + JSON body
├── handlers/              # backup (POST/GET per table), ping/healthcheck, dashboard (+ HTML UI)
├── middleware/            # allowed_host → api_key → schema_version gates
├── session.rs             # signed dashboard session cookie
├── validation/            # envelope decode, per-table specs (fields + row_check), fixtures
└── store/                 # `Store` trait, SQLite impl, migrations/ (embedded via sqlx::migrate!)
tests/contract.rs          # end-to-end wire contract suite over a real temp SQLite DB
build.rs                   # rerun-if-changed on src/store/migrations
Dockerfile, compose.yml    # static musl binary on Alpine; DB bind-mounted
.github/workflows/         # release-on-commit + ghcr-publish (fmt/clippy/test gate)
```

## Building and Running

```bash
cargo run                                                   # needs API_KEY etc. exported; .env is not auto-loaded
cargo test --locked                                         # unit + contract tests
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
docker compose up -d --build
```

Config is env-only: `API_KEY`, `DASHBOARD_PASSWORD`, `ALLOWED_HOST`, `APP_HOST`,
`APP_PORT` (default 3000), `DB_DATABASE`. See the README tables.

## Development Conventions

- **Validation pipeline** (`handlers/backup.rs` `rows_from_body`): envelope decode →
  `validate_rows(spec)` (unknown keys, then required/enum in spec order, then the
  table's `row_check`) → duplicate id → typed `rows_into`. First violation wins; 400
  message formats are part of the contract — change them only with the app.
- **Nullable field:** `#[serde(default)] Option<T>` in `models.rs` plus
  `required: false` in the spec. **Enum:** serde-renamed Rust enum, `enum_values` in
  the spec, str↔enum mapping in `store/sqlite.rs`. **Cross-field rule:** a
  `row_check` fn on the `TableSpec`.
- **Migrations:** add a new timestamped file in `src/store/migrations/`; never edit
  an applied one (sqlx checksums). SQLite can't drop NOT NULL in place → rebuild the
  table (create `_new`, copy, drop, rename, recreate indexes), as in 000006. Add a
  migration test from the previous schema's rows (see `sqlite.rs` tests).
- **Tests:** contract tests write the schema version literally (`"7"`) on purpose.
  Test names describe behaviour (`..._rejects_..._with_400`).
- Handlers are async; share state via `web::Data<Arc<dyn Store>>`; errors via
  `ApiError` (`ResponseError`). No `unwrap()` outside tests.

## Release and Deployment

- A push to `main` whose head commit is `chore(release): X version` creates tag and
  release X and triggers `ghcr-publish.yml` (fmt/clippy/test gate, then the image).
  Keep `Cargo.toml`'s version aligned with X. CI runs only at release time.
- Upgrades that migrate the DB are not reversible in place: an older binary refuses
  a DB with unknown applied migrations. The README's "Upgrading" section tells users
  to `sqlite3 .backup` first; keep it current for each schema bump.

## Agent Notes

- **Mandatory:** before thinking about or writing any code change, every agent MUST
  load the project skills `actix-web` and `rust-best-practices` via the Skill tool
  (`skill: "actix-web"`, `skill: "rust-best-practices"`). No exceptions — this applies
  to every modification, however small.
- Do not commit, push or release without being asked.
