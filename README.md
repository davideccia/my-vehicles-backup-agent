# my_vehicles-backup-agent

[![GHCR publish](https://github.com/davideccia/my-vehicles-backup-agent/actions/workflows/ghcr-publish.yml/badge.svg)](https://github.com/davideccia/my-vehicles-backup-agent/actions/workflows/ghcr-publish.yml)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)
![actix-web](https://img.shields.io/badge/actix--web-4-blue)

> Single-binary backup agent for the **My Vehicles** app, written in Rust on [actix-web 4](https://actix.rs/).

A behavior-compatible replacement for the original Go/Goravel agent: same
routes, same JSON shapes, same status codes as the wire contract spoken by the
Flutter app (`~/www/my_vehicles`) and the Kotlin app before it. Backup JSON
produced by either client restores unchanged, and data written by this agent
is readable by the original Go agent's clients.

## Features

- **Zero-setup storage** — a single SQLite file, created at startup together
  with its parent directory; migrations are embedded in the binary and run
  automatically. No manual setup step.
- **Full-table mirror sync** — each POST replaces the table's contents in one
  transaction (an empty `data` list wipes it).
- **Strict validation** — unknown keys/fields, missing required fields, enum
  mismatches, duplicate ids and JSON type errors are all rejected with `400`.
- **Fail-closed auth** — constant-time `x-api-key` comparison; an unset server
  key rejects every protected route. Optional `ALLOWED_HOST` gate blocks
  direct `IP:PORT` access behind a reverse proxy.
- **One static binary** — musl build, ~10 MB Alpine runtime image, non-root,
  Docker healthcheck included.

## Quick start

With Docker Compose (recommended):

```bash
cp .env.example .env   # then set a real API_KEY
docker compose up -d --build
```

Or from source (requires Rust ≥ 1.85, edition 2024):

```bash
API_KEY=your-secret cargo run
```

The server listens on `0.0.0.0:3000` by default. Try it:

```bash
curl http://localhost:3000/healthcheck
# {"status":"ok"}

curl "http://localhost:3000/ping?version=6"
# {"status":"ok","schema_version":"6","timestamp":"2026-12-29T10:00:00.000Z"}

curl -H "x-api-key: your-secret" "http://localhost:3000/dashboard/stats?version=6"
# {"data":{"vehicles":0,"refuels":0,"services":0,"service_types":0,"service_reminders":0}}
```

> [!NOTE]
> The binary does **not** auto-load `.env` files — export the variables or use
> `set -a; . ./.env; set +a` when running via cargo. Docker Compose reads
> `.env` through `env_file`.

## API

| Method | Path | Host gate | API key | Version gate |
|---|---|---|---|---|
| GET | `/healthcheck` | no | no | no |
| GET | `/ping?version=6` | yes | no | yes → 409 |
| GET | `/dashboard/stats?version=6` | yes | yes → 401 | yes |
| POST | `/backup/{table}` | yes | yes | yes (body `version`) |
| GET | `/backup/{table}?version=6` | yes | yes | yes |

`{table}` is one of: `vehicles`, `vehicle_refuels`, `vehicle_service_types`,
`vehicle_services`, `vehicle_service_reminders`.

Key semantics:

- **JSON snake_case everywhere**; dates are **epoch-day integers**. Optional
  fields accept omitted or `null` on input; GET output emits `null`.
- **API key** via the `x-api-key` header, compared in constant time. A
  missing/wrong key — or an unset server key — returns
  `401 {"error":"unauthorized"}` on every protected route.
- **Version gate:** GET reads `?version=`, POST reads the body's `version`
  field. A mismatch returns
  `409 {"error":"version_mismatch","expected":"6","received":"<x>"}`.
- **Host gate:** when `ALLOWED_HOST` is set, requests whose `Host` header
  doesn't match it return `403 {"error":"forbidden"}` (checked before the API
  key; `/healthcheck` is always exempt).
- **POST** responds `201 {"upserted_count":N,"deleted_count":M}`;
  **GET** responds `200 {"version":"6","data":[rows]}`.
- Internal failures return `500 {"error":"internal_error"}`; the real error
  is logged, never leaked.

> [!NOTE]
> The schema version is fixed at **`"6"`** — hardcoded in the binary, never
> read from the environment. Clients must send `version=6` or receive `409`.

Exact response/error bodies and parity corner cases:
[docs/01-contract.md](docs/01-contract.md).

## Configuration

Environment variables only — no config file:

| Variable | Default | Description |
|---|---|---|
| `API_KEY` | *(empty)* | Shared secret for protected routes. Empty/unset → every protected route returns 401. |
| `ALLOWED_HOST` | *(empty)* | Public URL (e.g. `https://backup.my-vehicles.com`). When set, only requests whose `Host` header matches it are accepted; direct `http://IP:PORT` access returns 403. Empty/unset disables the check; an invalid value aborts startup. |
| `APP_HOST` | `0.0.0.0` | Bind address. Keep `0.0.0.0` in Docker; `127.0.0.1` would only be reachable from inside the container. |
| `APP_PORT` | `3000` | Bind port. The Docker healthcheck is baked at 3000 — remap the *host* port instead (e.g. `-p 8080:3000`), or override the healthcheck (see [deployment docs](docs/02-deployment.md#healthcheck)). |
| `DB_DATABASE` | `storage/database/database.sqlite` | SQLite file path, relative to the workdir (`/www` in Docker, repo root under cargo). Created automatically. |

`RUST_LOG` is honored for log filtering (default `info`); it is optional and
not part of the contract.

## Security

> [!WARNING]
> v1 serves **plain HTTP — no TLS**. The API key and all backup data travel in
> cleartext. Run the agent only on a trusted LAN (e.g. home network,
> phone ↔ desktop). For remote access, put a TLS-terminating reverse proxy in
> front and set `ALLOWED_HOST`.

- `ALLOWED_HOST` is **defense in depth, not authentication**: the `Host`
  header is client-controlled. The API key remains the real gate.
- The container runs as a non-root user; root is used only to fix bind-mount
  ownership in the entrypoint. No secrets are baked into the image.
- The data is a single SQLite file — stop the container and copy it, or use
  `sqlite3 ... ".backup"` for online backups. See
  [deployment docs](docs/02-deployment.md#volumes--persistence).

## Development

```bash
cargo test                                          # unit + contract tests
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt
```

Release flow (GitHub Actions): a push to `main` whose head commit message is
`chore(release): X version` makes `release-on-commit` create tag and release
`X`, which then triggers `ghcr-publish`. That workflow gates on fmt, clippy
and the full test suite, then builds the Docker image and pushes
`ghcr.io/<repo>:X` and `:latest` (keeping the 3 most recent versions).
`Cargo.lock` is committed and must stay committed.

## Documentation

- [docs/00-roadmap.md](docs/00-roadmap.md) — rewrite roadmap and status
- [docs/01-contract.md](docs/01-contract.md) — frozen interfaces and exact response/error bodies
- [docs/02-deployment.md](docs/02-deployment.md) — Docker and deployment details