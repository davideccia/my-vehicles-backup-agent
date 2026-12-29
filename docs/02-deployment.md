# 02 — Deployment (Docker & bare metal)

Phase 3A packaging for the Rust backup agent. Behavior mirrors the Go
reference (`~/Downloads/my-vehicles-an-backup-agent-v2`: `Dockerfile.prod`,
`compose.yml`, `entrypoint.sh`); internals are Rust-native.

Key facts that shape the packaging:

- **One static binary.** Built against musl (`rust:1.99-alpine`), so the
  runtime image (`alpine:3.24`) needs no libc or SQLite packages — sqlx 0.8
  bundles libsqlite3 statically.
- **Migrations are embedded** (`sqlx::migrate!`) and run automatically at
  startup. The runtime image contains only the binary: no `src/`, no
  migration files, no separate migrate command or entrypoint step.
- **The DB parent directory is created automatically** if missing (an
  improvement over Go, whose sqlite driver required it to exist).
- **Config is env-only**: `API_KEY`, `ALLOWED_HOST`, `APP_HOST`, `APP_PORT`,
  `DB_DATABASE`. The schema version `"6"` is hardcoded in the binary
  (`config::SCHEMA_VERSION`) and is deliberately **not** configurable via env.

## Prerequisites

- Docker with BuildKit (Docker 23+; the Dockerfile uses cache mounts and a
  heredoc `COPY`, both standard on modern Docker).
- A `.env` file: `cp .env.example .env`, then **set a real `API_KEY`**.
  With an empty/unset key every protected route returns 401 — only
  `/ping` and `/healthcheck` would work.

## Build

```bash
docker build -t my_vehicles-backup-agent:latest .
```

`.dockerignore` keeps the build context small: `target/`, `.git/`, `data/`,
`storage/`, `.env` and `.qwen/` are excluded, so `docker build .` transfers
only what the build needs (manifests, `src/`, Dockerfile).

## Run with Docker

```bash
docker run -d --name backup-agent \
  --env-file .env \
  -p 3000:3000 \
  -v ./data/sqlite:/www/storage/database \
  --restart unless-stopped \
  my_vehicles-backup-agent:latest
```

- `--env-file .env` supplies `API_KEY` etc. at runtime; **no secrets are baked
  into the image**.
- The bind mount keeps the SQLite file on the host at
  `./data/sqlite/database.sqlite` (see [Persistence](#volumes--persistence)).
- The container workdir is `/www` (Go parity), so the default
  `DB_DATABASE=storage/database/database.sqlite` resolves to
  `/www/storage/database/database.sqlite` — exactly the bind-mount target.

## Run with Docker Compose

```bash
cp .env.example .env   # then set API_KEY
docker compose up -d --build
```

`compose.yml` mirrors the Go reference: build context `.`, ports
`"3000:3000"`, `env_file: .env`, `DB_DATABASE=storage/database/database.sqlite`,
the separate `./data/sqlite:/www/storage/database` bind mount, and
`restart: unless-stopped`. There is **no `DB_CONNECTION`** var — the Rust
agent is SQLite-only in v1.

## Environment variables

| Variable | Default | Meaning |
|---|---|---|
| `API_KEY` | `""` (unset) | Shared secret for the `x-api-key` header. Empty/unset → **every protected route 401** (fail closed, Go parity). `/ping` and `/healthcheck` are exempt. |
| `ALLOWED_HOST` | `""` (unset) | Public URL the agent is reached through (e.g. `https://backup.my-vehicles.com`). When set, only requests whose `Host` header matches its host[:port] are accepted; direct `http://IP:PORT` access → **403**. Empty/unset disables the check. `/healthcheck` is always exempt. An invalid value aborts startup. |
| `APP_HOST` | `0.0.0.0` | Bind address. `0.0.0.0` = reachable from the LAN; `127.0.0.1` = local only (inside a container: unreachable from outside — keep `0.0.0.0` in Docker). |
| `APP_PORT` | `3000` | Bind port. See the [healthcheck caveat](#healthcheck) before changing it. |
| `DB_DATABASE` | `storage/database/database.sqlite` | SQLite file path, **relative to the workdir** (`/www` in Docker, repo root under cargo). Parent dir auto-created; migrations run at startup. |

No other vars are read. In particular there is no schema-version var — `"6"`
is compiled in. (`RUST_LOG` is honored by `tracing-subscriber` for log
filtering, default `info`; it is optional and not part of the contract.)

## Volumes & persistence

- The SQLite database lives at **`/www/storage/database/database.sqlite`**
  inside the container, bind-mounted from **`./data/sqlite/`** on the host.
  This directory is its own mount, kept separate from the rest of `storage/`
  (Go parity). The Dockerfile also declares `VOLUME ["/www/storage/database"]`,
  so a plain `docker run` without `-v` still persists data in an anonymous
  volume — but prefer the explicit bind mount for easy backups.
- **Bind-mount ownership:** Docker creates the host directory as root when it
  doesn't exist. The entrypoint (running as root, Go parity) `chown`s
  `/www/storage` to `appuser:appgroup` (uid/gid 1001), then drops privileges
  via `su-exec` and `exec`s the binary — the server itself never runs as root
  and becomes PID 1, so `docker stop` shuts it down gracefully.
- **Backing up:** the data is a single SQLite file. Safest: stop the container
  (`docker compose stop`) and copy `./data/sqlite/database.sqlite`, or use
  SQLite's online backup without stopping:

  ```bash
  sqlite3 ./data/sqlite/database.sqlite ".backup '/path/to/backup.sqlite'"
  ```

  Restoring is the reverse: put the file back at
  `./data/sqlite/database.sqlite` and start the agent. Migrations are
  idempotent and re-checked at every startup.

## Healthcheck

The image defines (Go-parity timing):

```
HEALTHCHECK --interval=10s --timeout=5s --start-period=10s --retries=5 \
  CMD wget -q -O /dev/null http://127.0.0.1:3000/healthcheck || exit 1
```

- Target is **`GET /healthcheck`**: unauthenticated, unversioned, plain 200.
  `/ping` is *not* used — it is version-gated (409 without `?version=6`).
- The probe issues a real **GET** (`wget -O /dev/null`), not Go's
  `wget --spider`: `--spider` sends HEAD, and actix-web answers 405 for HEAD
  on a GET-only route (Go's net/http auto-handles HEAD, which is why the
  reference can use `--spider`). Same target and timing, working probe.
- **`APP_PORT` caveat (Go parity):** the healthcheck port is baked at `3000`
  in the image. If you override `APP_PORT`, the server moves but the
  healthcheck keeps probing 3000 and the container will be marked unhealthy.
  Either keep `APP_PORT=3000` (recommended; remap the *host* port instead,
  e.g. `-p 8080:3000`), or override the healthcheck at run time:

  ```bash
  docker run ... \
    --health-cmd 'wget -q -O /dev/null http://127.0.0.1:8081/healthcheck || exit 1' \
    -e APP_PORT=8081 -p 8081:8081 my_vehicles-backup-agent:latest
  ```

## Security notes

- **Cleartext HTTP on the LAN.** v1 serves plain HTTP — there is no TLS. The
  `x-api-key` header (and all backup data) travels **in cleartext**. Run the
  agent only on a **trusted LAN** (e.g. your home network, phone ↔ desktop).
  Do not expose port 3000 to the internet; if remote access is ever needed,
  put a TLS-terminating reverse proxy in front (out of scope for v1).
- **Fail-closed auth:** unset/empty `API_KEY` rejects every protected route
  with 401; the key comparison is constant-time.
- **Optional host gate (`ALLOWED_HOST`):** behind a TLS-terminating reverse
  proxy, set `ALLOWED_HOST=https://backup.my-vehicles.com` so requests
  addressed to the raw `http://IP:PORT` are rejected with 403 (checked before
  the API key; `/healthcheck` stays open for the Docker healthcheck). The
  `Host` header is client-controlled and carries no scheme, so this is
  **defense in depth, not authentication** — it does not replace the API key
  or enforce TLS. Leave it unset for LAN/dev use where the app calls
  `http://IP:3000` directly.
- **Non-root runtime:** the server runs as `appuser` (uid 1001); root is used
  only for the bind-mount `chown` in the entrypoint.
- **No secrets in the image:** config arrives via `--env-file` / `env_file`.
  Keep `.env` out of version control.

## Running without Docker (development)

```bash
cargo run --release
```

Same env vars apply (a `.env` file is *not* auto-loaded by the binary — export
the vars or use `set -a; . ./.env; set +a`). The DB defaults to
`storage/database/database.sqlite` relative to the repo root. Requires a
recent stable Rust toolchain (edition 2024, Rust 1.85+; developed on 1.99.1).
