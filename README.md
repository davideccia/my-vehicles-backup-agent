# My Vehicles Backup Agent

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/kit/symbol/backup-agent-reversed.svg">
    <img src="brand/kit/symbol/backup-agent-ink.svg" alt="My Vehicles Backup Agent" width="120">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/davideccia/my-vehicles-backup-agent/actions/workflows/ghcr-publish.yml"><img src="https://github.com/davideccia/my-vehicles-backup-agent/actions/workflows/ghcr-publish.yml/badge.svg" alt="GHCR publish"></a>
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+">
  <img src="https://img.shields.io/badge/actix--web-4-blue" alt="actix-web 4">
</p>

> Single-binary backup agent for the **My Vehicles** app, written in Rust on [actix-web 4](https://actix.rs/).

Speaks the frozen wire contract of the companion **My Vehicles** Flutter app:
same routes, same JSON shapes, same status codes. Backup JSON produced by the
app restores unchanged.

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
- **Browser dashboard** — optional password-protected `/dashboard` with the
  per-table row counts; disabled (404) unless `DASHBOARD_PASSWORD` is set.

## Quick start

With Docker Compose (recommended):

```bash
cp .env.example .env   # set API_KEY, plus DASHBOARD_PASSWORD for the dashboard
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

curl "http://localhost:3000/ping?version=7"
# {"status":"ok","schema_version":"7","timestamp":"2026-12-29T10:00:00.000Z"}

curl -H "x-api-key: your-secret" "http://localhost:3000/dashboard/stats?version=7"
# {"data":{"vehicles":0,"refuels":0,"services":0,"service_types":0,"service_reminders":0}}
```

> [!NOTE]
> The binary does **not** auto-load `.env` files — export the variables or use
> `set -a; . ./.env; set +a` when running via cargo. Docker Compose reads
> `.env` through `env_file`.

## API

| Method | Path                         | Host gate | API key   | Version gate         |
| ------ | ---------------------------- | --------- | --------- | -------------------- |
| GET    | `/healthcheck`               | no        | no        | no                   |
| GET    | `/ping?version=7`            | yes       | no        | yes → 409            |
| GET    | `/dashboard/stats?version=7` | yes       | yes → 401 | yes                  |
| POST   | `/backup/{table}`            | yes       | yes       | yes (body `version`) |
| GET    | `/backup/{table}?version=7`  | yes       | yes       | yes                  |

`{table}` is one of: `vehicles`, `vehicle_refuels`, `vehicle_service_types`,
`vehicle_services`, `vehicle_service_reminders`.

The browser-facing routes (`GET /dashboard`, `POST /dashboard/login`,
`POST /dashboard/logout`) are not part of this machine-to-machine contract —
see [Dashboard](#dashboard).

Key semantics:

- **JSON snake_case everywhere**; dates are **epoch-day integers**. Optional
  fields accept omitted or `null` on input; GET output emits `null`.
- **API key** via the `x-api-key` header, compared in constant time. A
  missing/wrong key — or an unset server key — returns
  `401 {"error":"unauthorized"}` on every protected route.
- **Version gate:** GET reads `?version=`, POST reads the body's `version`
  field. A mismatch returns
  `409 {"error":"version_mismatch","expected":"7","received":"<x>"}`.
- **Host gate:** when `ALLOWED_HOST` is set, requests whose `Host` header
  doesn't match it return `403 {"error":"forbidden"}` (checked before the API
  key; `/healthcheck` is always exempt).
- **POST** responds `201 {"upserted_count":N,"deleted_count":M}`;
  **GET** responds `200 {"version":"7","data":[rows]}`.
- Internal failures return `500 {"error":"internal_error"}`; the real error
  is logged, never leaked.
- **Reminder cadence** (`vehicle_service_reminders`): `every` (km),
  `interval_value` + `interval_unit` (`DAYS` | `MONTHS` | `YEARS`) and
  `created_at` (epoch-day) are all nullable. A row needs `every` and/or the
  interval pair, and the pair is both set or both null; anything else is a
  `400`. Value ranges are left to the app.

> [!NOTE]
> The schema version is fixed at **`"7"`** — hardcoded in the binary, never
> read from the environment. Clients must send `version=7` or receive `409`;
> there is no compatibility with `"6"`. See
> [Upgrading from 0.2.x](#upgrading-from-02x-schema-6--7).

Exact response/error bodies and parity corner cases are encoded in the
contract suite: [tests/contract.rs](tests/contract.rs).

## Dashboard

A password-protected page at **`/dashboard`** shows how many rows each table
holds — the same five counters as `GET /dashboard/stats`, for humans instead
of machines.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/dashboard-counts-dark.png">
    <img src="docs/images/dashboard-counts-light.png" alt="Dashboard row counts: vehicles 3, vehicle_refuels 12, vehicle_service_types 5, vehicle_services 8, vehicle_service_reminders 2" width="640">
  </picture>
</p>

Set `DASHBOARD_PASSWORD`, open `http://localhost:3000/dashboard` and sign in.
The session is a signed cookie (HMAC-SHA256 keyed with the password,
`HttpOnly`, `SameSite=Lax`, scoped to `/dashboard`, 7 days); **Log out**
clears it. A wrong password keeps you on the form with an inline error.

| Sign in | Wrong password |
| ------- | -------------- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/dashboard-login-dark.png"><img src="docs/images/dashboard-login-light.png" alt="Dashboard login form with a password field and a Sign in button" width="320"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/dashboard-login-error-dark.png"><img src="docs/images/dashboard-login-error-light.png" alt="Dashboard login form showing the inline error Wrong password." width="320"></picture> |

> [!IMPORTANT]
> **Fail-closed:** with `DASHBOARD_PASSWORD` empty or unset the dashboard is
> disabled — `/dashboard`, `/dashboard/login` and `/dashboard/logout` all
> answer `404`, indistinguishable from routes that do not exist. The password
> is deliberately separate from `API_KEY`: reading counts must not require
> the key that can rewrite or delete backups via `POST /backup/*`.

The page is server-rendered HTML with inline CSS and the brand mark: no
JavaScript, no external assets, light/dark via `prefers-color-scheme`,
readable on a phone. It sits behind the same optional `ALLOWED_HOST` gate as
the rest of the service, and the backup API is untouched — `/dashboard/stats`
keeps its API-key and version gates.

## Configuration

Environment variables only — no config file:

| Variable       | Default                            | Description                                                                                                                                                                                                                           |
| -------------- | ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `API_KEY`      | _(empty)_                          | Shared secret for protected routes. Empty/unset → every protected route returns 401.                                                                                                                                                  |
| `DASHBOARD_PASSWORD` | _(empty)_                    | Password for the browser dashboard at `/dashboard`. Empty/unset → the dashboard is disabled and its three routes return 404. Separate from `API_KEY`.                                                                                 |
| `ALLOWED_HOST` | _(empty)_                          | Public URL (e.g. `https://backup.my-vehicles.com`). When set, only requests whose `Host` header matches it are accepted; direct `http://IP:PORT` access returns 403. Empty/unset disables the check; an invalid value aborts startup. |
| `APP_HOST`     | `0.0.0.0`                          | Bind address. Keep `0.0.0.0` in Docker; `127.0.0.1` would only be reachable from inside the container.                                                                                                                                |
| `APP_PORT`     | `3000`                             | Bind port. The Docker healthcheck is baked at 3000 — remap the _host_ port instead (e.g. `-p 8080:3000`), or override the healthcheck in the Dockerfile.                                                                              |
| `DB_DATABASE`  | `storage/database/database.sqlite` | SQLite file path, relative to the workdir (`/www` in Docker, repo root under cargo). Created automatically.                                                                                                                           |

`RUST_LOG` is honored for log filtering (default `info`); it is optional and
not part of the contract.

## Deployment

Every release publishes the image to GHCR via the
[`ghcr-publish`](.github/workflows/ghcr-publish.yml) workflow:
`ghcr.io/davideccia/my-vehicles-backup-agent`, tagged `:latest` plus one tag
per version. The container runs as non-root, has a built-in healthcheck on
`/healthcheck`, and keeps its data in `/www/storage/database`.

### Environment variables

All configuration is env-only (full semantics in [Configuration](#configuration)):

| Variable       | Example                            | Purpose                                                                                                   |
| -------------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------- |
| `API_KEY`      | `a-long-random-secret`             | Shared secret for the `x-api-key` header. Set a real value: if empty, every protected route returns 401.  |
| `DASHBOARD_PASSWORD` | `a-second-long-random-secret` | Enables the browser dashboard at `/dashboard`; empty/unset keeps it disabled (404). Use a value different from `API_KEY`. |
| `ALLOWED_HOST` | `https://backup.example.com`       | Optional host gate for use behind a reverse proxy; empty disables it.                                     |
| `APP_HOST`     | `0.0.0.0`                          | Bind address. Keep `0.0.0.0` in Docker so the published port is reachable.                                |
| `APP_PORT`     | `3000`                             | Bind port. The healthcheck is baked at 3000 — remap the _host_ port instead of changing this.             |
| `DB_DATABASE`  | `storage/database/database.sqlite` | SQLite path relative to `/www`. Keep it inside the mounted volume so data survives container replacement. |
| `RUST_LOG`     | `info`                             | Optional log filter (default `info`).                                                                     |

### docker run

```bash
cp .env.example .env   # set API_KEY, plus DASHBOARD_PASSWORD for the dashboard

docker run -d --name backup-agent \
  --env-file .env \
  -p 3000:3000 \
  -v ./data/sqlite:/www/storage/database \
  --restart unless-stopped \
  ghcr.io/davideccia/my-vehicles-backup-agent:latest
```

The bind mount keeps the database on the host (`./data/sqlite`); the
entrypoint fixes its ownership, then drops to the non-root user. Migrations
run automatically at startup — no setup step.

### docker compose

The repo's [compose.yml](compose.yml) builds from source
(`docker compose up -d --build`). To run the published image instead:

```yaml
services:
  app:
    image: ghcr.io/davideccia/my-vehicles-backup-agent:latest
    ports:
      - "3000:3000"
    env_file: .env
    volumes:
      - ./data/sqlite:/www/storage/database
    restart: unless-stopped
```

```bash
docker compose up -d
```

> [!TIP]
> In production pin a version tag (e.g. `:1.0.0`) rather than `:latest`.
> If the GHCR package is private, run `docker login ghcr.io` first.

### Upgrading from 0.2.x (schema 6 → 7)

0.3.0 speaks schema **`"7"`** only and migrates the SQLite file at startup
(`vehicle_service_reminders` is rebuilt; existing reminders keep their km
`every`, the new columns start as `NULL`).

1. **Back up the database first**, e.g. with the container stopped:
   `sqlite3 ./data/sqlite/database.sqlite ".backup ./database-v6.sqlite"`.
2. Pull and start the new image; the migration runs automatically.
3. Update the **My Vehicles app to 1.1.0** at the same time: app and server
   must move together. A schema-6 client gets `409` from 0.3.0, and the
   1.1.0 app gets `409` from a 0.2.x server.

> [!WARNING]
> **Rollback is not possible in place.** Once migrated, the database refuses
> to start under 0.2.x (unknown applied migration). To go back, restore the
> `.backup` copy and run the 0.2.x image.

## Security

> [!WARNING]
> v1 serves **plain HTTP — no TLS**. The API key and all backup data travel in
> cleartext. Run the agent only on a trusted LAN (e.g. home network,
> phone ↔ desktop). For remote access, put a TLS-terminating reverse proxy in
> front and set `ALLOWED_HOST`.

- `ALLOWED_HOST` is **defense in depth, not authentication**: the `Host`
  header is client-controlled. The API key remains the real gate.
- The dashboard session cookie is `HttpOnly` and `SameSite=Lax`, with no
  `Secure` flag on purpose: TLS terminates at the reverse proxy and plain
  HTTP on a LAN must still work. Sessions are stateless (HMAC of the expiry
  keyed with `DASHBOARD_PASSWORD`), so changing the password invalidates
  every existing session.
- The container runs as a non-root user; root is used only to fix bind-mount
  ownership in the entrypoint. No secrets are baked into the image.
- The data is a single SQLite file — stop the container and copy it, or use
  `sqlite3 ... ".backup"` for online backups. The bind mounts are defined
  in [compose.yml](compose.yml).

## Brand

The mark is the **M-tornante** of the My Vehicles app with a database badge
(amber tile + ink cylinder): the backup of your vehicle data. Full kit — symbol,
lockups, web/app icons and usage guidelines — lives in [`brand/`](brand/README.md).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/kit/symbol/backup-agent-reversed.svg">
    <img src="brand/kit/symbol/backup-agent-ink.svg" alt="Backup Agent symbol" width="96">
  </picture>
</p>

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
