# 00 — Roadmap: Rust rewrite of the My Vehicles backup agent

Rewrite the original backup agent **completely** in Rust/actix-web, keeping it
**behavior-compatible** with the existing clients (Flutter app `~/www/my_vehicles`,
Kotlin app before it). This roadmap is organized for **multiple agents working
simultaneously**: serial foundations, then parallel workstreams with strict file
ownership, then serial integration gates.

## Sources of truth (read-only references)

| Reference | Path | Role |
|---|---|---|
| Wire contract | `~/www/my_vehicles/docs/03-backup-settings-i18n.md` §1 | **Normative** API contract (endpoints, shapes, status codes, sequences) |
| Original agent (Go/Goravel) | `~/Downloads/my-vehicles-an-backup-agent-v2` | Behavior spec: routes, middleware, validation specs, sync semantics, migrations, Docker setup |
| Flutter client | `~/www/my_vehicles/lib/data/services/backup/` | How the client actually calls the API (`backup_api.dart`, models) |
| actix-web skill | `.agents/skills/actix-web/` (`SKILL.md`, `advanced.md`) | Framework patterns — **every agent must load it before thinking/writing code** |

Rule (same as the Flutter rewrite): **behavior and data compatibility must match;
internals are free.** Where references disagree, the wire contract doc wins, then
the Go code, then the Flutter client.

## Current state

- **Phases 0–1 complete:** all domain layers implemented and unit-tested
  (store+SQL migrations, validation, middleware, ping, backup/dashboard
  handlers) — 183 tests green, clippy/fmt clean, no stubs left.
  `main.rs` still registers only `/healthcheck`: full route/middleware/store
  wiring + contract tests are Phase 2. `#![expect(dead_code)]` in `main.rs`
  is a scaffold aid — remove in Phase 2.
- Dependencies: actix-web 4, sqlx 0.8 (sqlite), serde/serde_json, tokio,
  chrono, subtle, tracing/tracing-subscriber, async-trait, thiserror.
- No CI, no README yet (Phase 3).

## Target contract (summary — full detail in the wire contract doc)

Routes (unprefixed, default port **3000**, bind `0.0.0.0` for LAN):

| Method | Path | API key | Version gate |
|---|---|---|---|
| GET | `/healthcheck` | no | no |
| GET | `/ping?version=6` | no | yes → 409 |
| GET | `/dashboard/stats?version=6` | yes → 401 | yes |
| POST | `/backup/{table}` | yes | yes (body `version`) |
| GET | `/backup/{table}?version=6` | yes | yes |

`{table}` ∈ `vehicles`, `vehicle_refuels`, `vehicle_service_types`,
`vehicle_services`, `vehicle_service_reminders`.

- **JSON snake_case everywhere**; dates are **epoch-day integers**; nulls omitted
  or `null` (both accepted for optional fields).
- **Version gate:** GET reads `?version=`; POST peeks the body's `version` field.
  Mismatch → `409 {"error":"version_mismatch","expected":"6","received":"<x>"}`.
- **API key:** `x-api-key` header, constant-time compare; missing/wrong (or unset
  server key) → `401`. `/ping` and `/healthcheck` exempt.
- **POST semantics:** full-table mirror in **one transaction** — payload rows
  replace the table (delete-all + insert-all is fine; no server-managed columns).
  Empty `data` wipes the table. Response **201** `{"upserted_count":N,"deleted_count":M}`
  (`deleted_count` = pre-existing rows whose id is not in the payload).
- **Strict validation → 400 `{"error":"<message>"}`:** unknown top-level key
  (only `version`,`data`), unknown row field, missing/null required field, enum
  mismatch (`fuel_type` ∈ `PETROL|DIESEL`, `fuel_unit` = `LITERS`), duplicate `id`
  in payload, JSON type mismatch, unreadable body → `invalid_body`.
- **GET table:** `200 {"version":"6","data":[rows]}`. **Ping:**
  `{"status":"ok","schema_version":"6","timestamp":"<UTC ISO ms>"}`.
  **Stats:** `{"data":{"vehicles":n,"refuels":n,"services":n,"service_types":n,"service_reminders":n}}`.
- **500** → `{"error":"internal_error"}` (log the real error, never leak it).
- Row shapes and required/optional fields: wire contract §1.3 (mirrors
  `app/http/requests/backup_specs.go` in the Go reference).
- **Out of scope for v1:** the Go `attachments` table (no routes, excluded by the
  Flutter client), Goravel's web welcome page, sessions/queues/mail/telemetry.

## Open decisions — RESOLVED in Phase 0 (2026-12-28)

1. **Database: SQLite-only for v1** via `sqlx` 0.8 (async, migrations,
   no blocking I/O in handlers). Postgres/MySQL parity is a later phase.
   Default file `storage/database/database.sqlite`, overridable via
   `DB_DATABASE`.
2. **Config: env vars only** — `API_KEY`, `APP_HOST` (default `0.0.0.0`),
   `APP_PORT` (default `3000`), `DB_DATABASE`. **The schema version is
   hardcoded in code** (`config::SCHEMA_VERSION = "6"`), never read from env
   (explicit user requirement; matches Go `config/backup.go`). No config file.
3. **Multi-DB later: yes, kept additive** — the store layer is behind the
   dyn-compatible `Store` trait (`async-trait`) from day one.

Full frozen interfaces and parity notes: `docs/01-contract.md`.

## Target architecture (the seams that make parallel work possible)

```
src/
├── main.rs          # entrypoint: config, pool, migrations, HttpServer, routes
├── config.rs        # env → Config { api_key, host, port, db_path, schema_version }
├── error.rs         # ApiError implementing ResponseError → exact status/JSON shapes
├── middleware/
│   ├── api_key.rs   # constant-time x-api-key check (401)
│   └── version.rs   # schema gate: query on GET, body-peek on POST (409)
├── validation/
│   ├── envelope.rs  # strict {"version","data"} decode (deny unknown keys)
│   └── specs.rs     # per-table field specs + row validation + duplicate-id check
├── store/
│   ├── mod.rs       # Store trait: sync_table / fetch_table / count (per table)
│   ├── sqlite.rs    # sqlx impl, one transaction per sync, chunked inserts
│   └── migrations/  # 5 tables, column names/types mirror Go migrations
├── handlers/
│   ├── ping.rs      # /healthcheck, /ping
│   ├── dashboard.rs # /dashboard/stats
│   └── backup.rs    # 10 routes: thin wrappers over validation + store
└── models.rs        # serde row structs (snake_case), enums, epoch-day ints
```

**Contract between workstreams:** `Store` trait + `ApiError` + `models` +
validation function signatures are frozen in Phase 0. Parallel agents code
against these interfaces; nobody edits another stream's files.

## Execution plan

```
Phase 0 (serial, 1 agent) ── foundations + frozen interfaces
        │
        ├── Phase 1A (agent A): store/sqlite + migrations      ─┐
        ├── Phase 1B (agent B): validation + models            ─┼── parallel
        ├── Phase 1C (agent C): middleware + ping/health       ─┤
        └── Phase 1D (agent D): backup/dashboard handlers      ─┘
        │            (D codes against Store trait + mock)
Phase 2 (serial, 1 agent) ── integration + contract tests (GATE)
        │
        ├── Phase 3A (agent E): Docker + deployment docs       ─┐ parallel
        └── Phase 3B (agent F): README + CI + cleanup          ─┘
        │
Phase 4 (serial) ── end-to-end vs real client (GATE) → release
```

### Phase 0 — Foundations (serial, blocking; one agent)

Everything parallel depends on this. Small, fast, no domain logic yet.

- [x] 0.1 Fix the build: real `#[actix_web::main] async fn main()`, `cargo fmt`
      the one-line `main.rs`, register a temporary `/healthcheck`. `cargo check` clean.
- [x] 0.2 Add deps: `sqlx` (sqlite, runtime-tokio, migrate), `serde`/`serde_json`,
      `tokio`, `chrono` (timestamp), `subtle` (constant-time compare), `tracing` +
      `tracing-subscriber` (or actix `Logger`). Verify each against crates.io usage.
- [x] 0.3 Create the module skeleton above with **frozen signatures**:
      `Store` trait, `ApiError` variants → status/body mapping, row structs in
      `models.rs` (all 5 tables, exact snake_case fields), validation fn signatures,
      `Config`. Stub bodies (`todo!()`) are fine; the crate must compile.
- [x] 0.4 Write `docs/01-contract.md`: the frozen interface signatures + the
      contract summary above + exact error bodies. This is the shared brief for
      all parallel agents.
- [x] 0.5 Decide and record the open decisions above.

**Gate 0:** `cargo check` + `cargo clippy` clean; interfaces committed to
`docs/01-contract.md`. Only after this may Phases 1A–1D start.

### Phase 1 — Parallel workstreams (4 agents simultaneously)

Each agent: load the `actix-web` skill first; own **only** its listed files;
unit-test its own code; `cargo check/clippy/fmt/test` before reporting done.
If a frozen interface turns out wrong, **stop and report** — do not change
shared files unilaterally (the integrator resolves it in Phase 2).

**Agent A — Store (files: `store/**`, `src/migrations` if separate)**
- [x] sqlx SQLite pool setup helper + migrations for the 5 tables mirroring the
      Go migrations (names, types, nullability, PK `id` varchar(36), unique
      `plate_number`, `color` default `#4CAF50`). No FK constraints (parity).
- [x] `sync_table`: one transaction; compute `deleted_count` from existing ids
      not in payload; delete-all + chunked insert-all (chunk ≤ 200 rows, SQLite
      bind-variable ceiling); `fetch_table`; per-table `count`.
- [x] Tests: mirror semantics (replace, wipe on empty, deleted_count math),
      atomicity (failure leaves table untouched), round-trip of every row shape
      incl. nulls and epoch-day ints. Use in-memory SQLite.

**Agent B — Validation + models (files: `validation/**`, `models.rs`)**
- [x] Strict envelope decode: only `version` + `data` keys, else 400; unreadable
      body → `invalid_body`.
- [x] Per-table specs exactly as `backup_specs.go` / wire contract §1.3:
      required/optional, enums, JSON type checks, unknown row fields rejected,
      duplicate `id` detection with the Go message format.
- [x] Optional fields: accept omitted or `null`; required null → 400.
- [x] Tests: one case per rejection class per table, plus happy paths; pure
      unit tests, no DB, no HTTP.

**Agent C — Middleware + ping/health (files: `middleware/**`, `handlers/ping.rs`, `config.rs`, `error.rs`)**
- [x] API-key middleware: constant-time compare (`subtle`), 401 body parity;
      unset server key rejects everything protected (Go parity).
- [x] Version middleware: GET query / POST body-peek (read body once, restore it
      for the handler — actix `Payload` buffering), 409 body with
      `expected`/`received` (empty string when absent/unparseable).
- [x] `/healthcheck` (plain 200, no gates), `/ping` (version-gated, no key) with
      UTC ISO-ms timestamp via `chrono`.
- [x] `ApiError` → exact JSON/status mapping incl. 500 `internal_error` + logging.
- [x] Tests: actix `test` utils — gate matrices (key ok/bad/missing × version
      ok/bad/missing) for GET and POST, ping timestamp format, healthcheck.

**Agent D — Backup + dashboard handlers (files: `handlers/backup.rs`, `handlers/dashboard.rs`)**
- [x] 10 backup routes as thin wrappers: decode → validate → `Store::sync_table`
      → 201 counts; GET → `{"version","data"}` echoing the request's version.
- [x] `/dashboard/stats`: five counts in the `data` envelope.
- [x] Code against the `Store` trait with an in-memory mock (no dependency on
      Agent A's completion); wire the real store in Phase 2.
- [x] Tests with mock store: status codes, response shapes, validation errors
      surface as 400, store failure → 500 `internal_error`.

**Gate 1 (per agent):** own tests green, `cargo check` clean on the shared
skeleton, no edits outside owned files.

**Gate 1 PASSED (2026-12-28, verified by integrator):** 183 tests / 0 failed /
0 ignored; `cargo fmt --check`, `clippy --all-targets --all-features --locked
-- -D warnings` clean; no `todo!()` left; only owned files changed.
Notes carried into Phase 2:
- Middleware order: last `.wrap` runs first → key-first needs
  `.wrap(from_fn(schema_version)).wrap(from_fn(api_key))`.
- POST body buffering uses the app `PayloadConfig` (default 256 KB); Go reads
  unlimited. Raise `PayloadConfig` if real backups exceed it.
- POST handlers filter `duplicate_id == Some("")` (Go `if dup != ""` parity).
- Unreachable-via-HTTP null corners (bare `null` body, `version:null`,
  `data:[null]`) differ slightly from Go in `decode_envelope`; the version
  middleware 409-gates them first. Re-check in the contract suite.
- `main.rs` still registers only `/healthcheck`; full wiring is Phase 2.1.

### Phase 2 — Integration (serial, one agent; the critical gate)

- [ ] 2.1 Replace `todo!()` stubs, wire real store + middleware + handlers in
      `main.rs` (route table exactly as the contract; middleware scope: key+version
      group for stats/backup, version-only for ping, none for healthcheck).
- [ ] 2.2 Resolve any interface drift reported by Phase 1 agents; update
      `docs/01-contract.md` if signatures changed.
- [ ] 2.3 **Contract test suite** (`tests/contract.rs`, real HTTP via
      `actix_web::test` + temp SQLite): replay the wire contract §1 end to end —
      every endpoint, every error class, full backup sequence (5 POSTs in client
      order) and restore sequence (5 GETs), empty-table wipe, version mismatch,
      wrong key. Where possible, generate expectations from the Go reference's
      `tests/feature/backup_test.go`.
- [ ] 2.4 `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` all clean.

**Gate 2:** full contract suite green. No Phase 3 work merges before this.

### Phase 3 — Packaging (2 agents in parallel, after Gate 2)

**Agent E — Deployment (files: `Dockerfile`, `compose.yml`, `.env.example`, `docs/02-deployment.md`)**
- [ ] Multi-stage Dockerfile (build → slim runtime), `HEALTHCHECK` hitting
      `/healthcheck`, port 3000, volume for `storage/database/`, env parity with
      the Go `.env.example` (`API_KEY`, `APP_HOST`, `APP_PORT`, `DB_DATABASE`).
- [ ] `compose.yml` mirroring the reference (separate bind mount for the DB file).

**Agent F — Docs + CI (files: `README.md`, `.github/workflows/ci.yml`, `.gitignore`)**
- [ ] README: what it is, API table, configuration, run instructions (cargo +
      Docker), compatibility note (schema `"6"`, Flutter/Kotlin clients).
- [ ] CI: fmt + clippy + test on push/PR.
- [ ] Keep `Cargo.lock` committed; ignore `storage/`, `.env`.

### Phase 4 — End-to-end validation (serial, final gate)

- [ ] 4.1 Run the agent (Docker or cargo) and exercise it with the **real Flutter
      app** (`~/www/my_vehicles`, phase 5 of its roadmap): ping → stats → full
      backup → wipe local → restore; verify counts and data round-trip.
      Fallback if the app's backup UI isn't ready: a script replicating §1.5/§1.6
      sequences with curl/httpie against both this agent and the Go reference,
      diffing responses.
- [ ] 4.2 Data compatibility check: backup JSON produced by the Kotlin/Flutter
      client restores into a DB whose rows match the Go agent's output for the
      same payload (column names, epoch-day ints, enum values).
- [ ] 4.3 Update this roadmap's status table; tag v0.1.0.

## Status

| Phase | Scope | Mode | Status |
|---|---|---|---|
| 0 | Foundations, frozen interfaces | serial | **Done** (2026-12-28, Gate 0 passed) |
| 1A–1D | Store / validation / middleware+ping / handlers | **4 agents parallel** | **Done** (2026-12-28, Gate 1 passed: 183 tests) |
| 2 | Integration + contract tests | serial | Ready |
| 3A–3B | Docker+deployment / README+CI | **2 agents parallel** | Blocked on 2 |
| 4 | E2E vs real client, release | serial | Blocked on 3 |

## Rules for every agent

1. **Load the `actix-web` skill before thinking about or writing any code** (AGENTS.md mandate).
2. Own only your assigned files; shared files (`main.rs`, `models.rs`, trait
   definitions, `Cargo.toml`) change only in serial phases or via the integrator.
3. Behavior parity is the goal, not code parity — idiomatic Rust/actix-web
   (extractors, `ResponseError`, `web::Data<Arc<…>>`, no blocking I/O in handlers).
4. Verify with `cargo check` / `cargo test` / `cargo clippy` / `cargo fmt` before
   reporting done; report failures honestly.
5. Do not commit or stage anything unless asked.
6. References (`~/www/my_vehicles`, `~/Downloads/my-vehicles-an*`) are **read-only**.
