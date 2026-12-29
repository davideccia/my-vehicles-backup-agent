# my_vehicles-backup-agent

A small, single-binary backup agent for the **My Vehicles** app, rewritten in
**Rust** on [actix-web 4](https://actix.rs/). It is a behavior-compatible
replacement for the original Go/Goravel agent and speaks the same wire
contract as the Flutter app (`~/www/my_vehicles`) and the Kotlin app before
it: same routes, same JSON shapes, same status codes.

Data lives in a single **SQLite** file. The file and its parent directory are
created automatically at startup, and migrations are embedded in the binary
and run automatically — there is no manual setup step.

## API

| Method | Path | API key | Version gate |
|---|---|---|---|
| GET | `/healthcheck` | no | no |
| GET | `/ping?version=6` | no | yes → 409 |
| GET | `/dashboard/stats?version=6` | yes → 401 | yes |
| POST | `/backup/{table}` | yes | yes (body `version`) |
| GET | `/backup/{table}?version=6` | yes | yes |

`{table}` is one of: `vehicles`, `vehicle_refuels`, `vehicle_service_types`,
`vehicle_services`, `vehicle_service_reminders`.

Key semantics:

- **JSON snake_case everywhere**; dates are **epoch-day integers**.
- **API key** via the `x-api-key` header, compared in constant time. A
  missing/wrong key — or an unset server key — returns `401` on every
  protected route.
- **Version gate:** GET reads `?version=`, POST reads the body's `version`
  field. A mismatch returns
  `409 {"error":"version_mismatch","expected":"6","received":"<x>"}`.
- **POST is a full-table mirror** in one transaction: the payload rows
  replace the table's contents (an empty `data` list wipes it). Success is
  `201 {"upserted_count":N,"deleted_count":M}`.
- **Strict validation → 400**: unknown keys/fields, missing required fields,
  enum mismatches, duplicate ids, and JSON type errors are all rejected.
- Internal failures return `500 {"error":"internal_error"}`; the real error
  is logged, never leaked.

## Configuration

Environment variables only — no config file:

| Variable | Default | Description |
|---|---|---|
| `API_KEY` | *(empty)* | Shared secret for protected routes. Empty/unset → every protected route returns 401. |
| `ALLOWED_HOST` | *(empty)* | Public URL (e.g. `https://backup.my-vehicles.com`). When set, only requests whose `Host` header matches it are accepted; direct `http://IP:PORT` access returns 403. Empty/unset disables the check. `/healthcheck` is always exempt. |
| `APP_HOST` | `0.0.0.0` | Bind address. |
| `APP_PORT` | `3000` | Bind port. |
| `DB_DATABASE` | `storage/database/database.sqlite` | SQLite file path (created automatically). |

The schema version is **hardcoded to `"6"`** in the code — it is never read
from the environment.

## Running

Requires Rust ≥ 1.85 (edition 2024).

```bash
API_KEY=your-secret cargo run
```

The server listens on `0.0.0.0:3000` by default.

### Docker

```bash
docker build -t my_vehicles-backup-agent .
docker run -p 3000:3000 --env-file .env \
  -v "$PWD/data/sqlite:/www/storage/database" \
  my_vehicles-backup-agent
```

Or with Compose:

```bash
cp .env.example .env   # then set API_KEY
docker compose up
```

The container workdir is `/www` (Go parity), so the default `DB_DATABASE`
resolves to the bind-mount target. See
[docs/02-deployment.md](docs/02-deployment.md) for the authoritative deployment
details.

## Development

```bash
cargo test                                          # unit + contract tests
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt
```

CI (GitHub Actions) runs fmt, clippy, and the full test suite on every push
and pull request. `Cargo.lock` is committed and must stay committed.

## Compatibility

The schema version is fixed at **`"6"`**: clients must send `version=6`
(query parameter on GET, body field on POST) or they receive `409`. Backup
JSON produced by the Kotlin/Flutter clients restores unchanged, and data
written by this agent is readable by the original Go agent's clients.

## Documentation

- [docs/00-roadmap.md](docs/00-roadmap.md) — rewrite roadmap and status
- [docs/01-contract.md](docs/01-contract.md) — frozen interfaces and exact response/error bodies
- [docs/02-deployment.md](docs/02-deployment.md) — Docker and deployment details
