//! Environment configuration, mirroring the Go agent's `.env` (Phase 0
//! decision #2). FROZEN in Phase 0; Agent C owns this file in Phase 1.

/// The only accepted schema version (wire contract §1.1). Fixed constant,
/// not configurable — matches `config/backup.go` in the Go reference.
pub const SCHEMA_VERSION: &str = "6";

#[derive(Debug, Clone)]
pub struct Config {
    /// `API_KEY` — shared secret for `x-api-key`. Empty (unset) means every
    /// protected route rejects with 401 (Go parity).
    pub api_key: String,
    /// `APP_HOST`, default `0.0.0.0` (LAN access).
    pub host: String,
    /// `APP_PORT`, default `3000`.
    pub port: u16,
    /// `DB_DATABASE`, default `storage/database/database.sqlite`.
    pub db_path: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("API_KEY").unwrap_or_default(),
            host: std::env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            port: std::env::var("APP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3000),
            db_path: std::env::var("DB_DATABASE")
                .unwrap_or_else(|_| "storage/database/database.sqlite".into()),
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
