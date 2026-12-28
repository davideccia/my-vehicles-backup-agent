# syntax=docker/dockerfile:1

# ─── Builder ──────────────────────────────────────────────────────────────────
# rust:1.99-alpine matches the local toolchain (rustc 1.99.1, edition 2024).
# The musl target produces a fully static binary, so the runtime image needs
# no libc or SQLite packages — sqlx 0.8 bundles libsqlite3 statically.
FROM rust:1.99-alpine AS builder

WORKDIR /build

# Manifests first: the dependency-download layer stays cached while src/
# changes. cargo fetch needs a parseable manifest, hence the dummy targets
# (removed again before the real sources are copied). A dummy-src dependency
# *prebuild* is not possible here: the sqlx::migrate! macro reads
# src/store/migrations at compile time.
COPY Cargo.toml Cargo.lock ./
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    mkdir -p src && touch src/main.rs src/lib.rs \
    && cargo fetch --locked \
    && rm -rf src

COPY src/ src/

# Cache mounts keep the registry and incremental build artifacts across
# builds on the same daemon. The binary is copied out of the target mount
# so the runtime stage can COPY it.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release --locked --bin my_vehicles-backup-agent \
    && cp target/release/my_vehicles-backup-agent /tmp/my_vehicles-backup-agent

# ─── Runtime ──────────────────────────────────────────────────────────────────
# Same base as the Go reference (alpine:3.24). Only wget (HEALTHCHECK) and
# su-exec (privilege drop in the entrypoint) are added.
FROM alpine:3.24

RUN apk add --no-cache wget su-exec \
    && addgroup -g 1001 -S appgroup \
    && adduser -S appuser -u 1001 -G appgroup

WORKDIR /www

COPY --from=builder --chown=appuser:appgroup /tmp/my_vehicles-backup-agent /www/my_vehicles-backup-agent

# Migrations are embedded in the binary (sqlx::migrate!) and run automatically
# at startup; the parent directory of DB_DATABASE is created if missing.
# No src/, migration files or separate migrate step are needed in this image.
RUN mkdir -p /www/storage/database \
    && chown -R appuser:appgroup /www/storage

# Bind-mount ownership fix, Go-parity (entrypoint.sh): Docker creates bind
# mounts as root when the host directory doesn't already exist. Stay root
# just long enough to chown the storage tree, then drop to the unprivileged
# appuser. `exec` makes the server PID 1, so `docker stop` signals reach it
# directly (correct graceful shutdown).
COPY --chmod=0755 <<'EOF' /www/entrypoint.sh
#!/bin/sh
set -e
chown -R appuser:appgroup /www/storage
exec su-exec appuser:appgroup /www/my_vehicles-backup-agent
EOF

# No secrets baked in: API_KEY and the other config arrive at runtime
# (`docker run --env-file .env` or compose `env_file`).

EXPOSE 3000

# SQLite data directory; compose.yml bind-mounts it separately from the
# rest of storage/ (Go parity).
VOLUME ["/www/storage/database"]

# Hits GET /healthcheck — unauthenticated and unversioned, unlike /ping.
# Timing mirrors the Go reference. Unlike Go's net/http (which auto-answers
# HEAD for GET handlers), actix-web returns 405 for HEAD on a GET-only route,
# so this uses a real GET (`wget -O /dev/null`) instead of Go's `--spider`.
# NOTE: the port is baked at 3000 even if APP_PORT is overridden (Go parity)
# — see docs/02-deployment.md.
HEALTHCHECK --interval=10s --timeout=5s --start-period=10s --retries=5 \
  CMD wget -q -O /dev/null http://127.0.0.1:3000/healthcheck || exit 1

ENTRYPOINT ["/www/entrypoint.sh"]
