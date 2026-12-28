# AGENTS.md — my_vehicles-backup-agent

Instructional context for AI agents working in this repository.

## Project Overview

`my_vehicles-backup-agent` is an early-stage Rust web service built on **actix-web 4** (edition 2024). Based on the name, it is intended to become a backup agent for a "my vehicles" application, but no backup/domain logic exists yet — the code is currently the actix-web starter example.

- **Language:** Rust, edition 2024 (requires a recent stable toolchain, Rust 1.85+)
- **Framework:** actix-web 4 (resolved to 4.25.0 in `Cargo.lock`)
- **Crate type:** binary (`src/main.rs`), no library target, no tests yet
- **Dependencies:** only `actix-web = "4"` so far

### Current state (important)

`src/main.rs` is a single line containing three handlers from the actix-web getting-started example:

- `GET /` → `hello()` — returns "Hello world!"
- `POST /echo` → `echo()` — echoes the request body
- `manual_hello()` — unregistered handler returning "Hey there!"

**The crate does not compile:** there is no `main` function (`error[E0601]`, verified with `cargo check`), and `App`, `HttpServer`, `web` are imported but unused. The first real task is wiring up an `#[actix_web::main] async fn main()` with `HttpServer::new(|| App::new().service(hello).service(echo)...)`, registering `manual_hello` via `.route("/hey", web::get().to(manual_hello))` or removing it.

## Repository Layout

```
├── Cargo.toml                  # package manifest (actix-web 4, edition 2024)
├── Cargo.lock                  # committed lockfile — keep it committed (binary crate)
├── src/main.rs                 # all application code (currently one line, no main fn)
├── .gitignore                  # ignores /target only
├── skills-lock.json            # lockfile for installed agent skills
├── .agents/skills/actix-web/   # project skill: actix-web guidance (SKILL.md + advanced.md)
└── .claude/skills/             # Claude-compatible skills directory
```

No README, CI configuration, Makefile, or test suite exists yet.

## Building and Running

Standard Cargo commands (no custom scripts or aliases are defined):

```bash
cargo build            # debug build (currently fails: missing main function)
cargo run              # build + run the server (once main exists)
cargo check            # fast type/borrow check — use this after edits
cargo test             # no tests exist yet; add them as logic is introduced
cargo clippy           # lint (recommended before committing)
cargo fmt              # format (recommended before committing)
```

There is no configured bind address yet; the actix-web convention (and the project skill's example) is `127.0.0.1:8080`.

## Development Conventions

Inferred from the existing code and the bundled actix-web skill (`.agents/skills/actix-web/SKILL.md` — consult it, and `advanced.md`, for framework patterns):

- **Routing:** prefer attribute macros (`#[get("/path")]`, `#[post("/path")]`) and register handlers with `App::new().service(...)`; use `.route()` for non-macro handlers.
- **Extractors:** use `web::Path`, `web::Query`, `web::Json`, `web::Data` instead of manual parsing.
- **Async:** handlers are `async fn ... -> impl Responder`; entry point should use `#[actix_web::main]`. Never do blocking I/O in handlers — use `web::block()`.
- **State:** share state via `web::Data<Arc<T>>`; avoid per-request cloning and global mutable state.
- **Errors:** implement `ResponseError` for custom error types rather than returning generic messages.
- **Formatting:** the current `main.rs` is minified onto one line — reformat with `cargo fmt` when touching it; follow standard rustfmt style going forward.
- **Dependencies:** verify a crate is in `Cargo.toml` before using it; only actix-web is present today (serde/tokio etc. must be added explicitly if needed).

## Agent Notes

- **Mandatory:** before thinking about or writing any code change, every agent MUST load the project skills `actix-web` and `rust-best-practices` via the Skill tool (`skill: "actix-web"`, `skill: "rust-best-practices"`). No exceptions — this applies to every modification, however small.
- The skill covers routing, extractors, middleware, state, and WebSocket; `advanced.md` covers custom middleware, error types, and graceful shutdown.
- Nothing is committed to git yet (all files untracked); do not commit or stage without being asked.
- When adding domain (backup) logic, introduce tests alongside it — there is no existing test harness to extend.
