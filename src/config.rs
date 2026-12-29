//! Environment configuration, env-only (Phase 0 decision #2). FROZEN in
//! Phase 0; Agent C owns this file in Phase 1.

/// The only accepted schema version (wire contract §1.1). Fixed constant,
/// not configurable.
pub const SCHEMA_VERSION: &str = "7";

#[derive(Debug, Clone)]
pub struct Config {
    /// `API_KEY` — shared secret for `x-api-key`. Empty (unset) means every
    /// protected route rejects with 401.
    pub api_key: String,
    /// `DASHBOARD_PASSWORD` — password for the browser dashboard, separate
    /// from `api_key`: reading counts must not require the key that can
    /// rewrite/delete backups. Empty (unset) means the dashboard is
    /// disabled — its routes answer 404, never fail open.
    pub dashboard_password: String,
    /// `APP_HOST`, default `0.0.0.0` (LAN access).
    pub host: String,
    /// `APP_PORT`, default `3000`.
    pub port: u16,
    /// `DB_DATABASE`, default `storage/database/database.sqlite`.
    pub db_path: String,
    /// `ALLOWED_HOST` — full URL (e.g. `https://backup.my-vehicles.com`)
    /// whose host[:port] incoming `Host` headers must match. `None`
    /// (unset/empty) disables the check. An unparseable value aborts
    /// startup rather than silently disabling the gate.
    pub allowed_host: Option<AllowedHost>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("API_KEY").unwrap_or_default(),
            dashboard_password: std::env::var("DASHBOARD_PASSWORD").unwrap_or_default(),
            host: std::env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            port: std::env::var("APP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3000),
            db_path: std::env::var("DB_DATABASE")
                .unwrap_or_else(|_| "storage/database/database.sqlite".into()),
            allowed_host: std::env::var("ALLOWED_HOST")
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
                .map(|value| {
                    AllowedHost::parse(&value).unwrap_or_else(|| {
                        panic!("ALLOWED_HOST is not a valid http(s) URL: {value:?}")
                    })
                }),
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// The host[:port] extracted from `ALLOWED_HOST`, compared against the
/// request's `Host` header. The scheme only supplies the default port
/// (https → 443, http → 80): the `Host` header carries no scheme, so TLS
/// enforcement stays with the reverse proxy.
#[derive(Debug, Clone)]
pub struct AllowedHost {
    host: String,
    port: u16,
}

impl AllowedHost {
    /// Parse a full URL (`https://host[:port][/path]`). The scheme is
    /// optional and defaults to https. Returns `None` for anything that is
    /// not a valid http(s) authority.
    pub fn parse(value: &str) -> Option<Self> {
        let (scheme, rest) = value.split_once("://").unwrap_or(("https", value));
        let default_port = match scheme {
            "https" => 443,
            "http" => 80,
            _ => return None,
        };
        let authority = rest.split(['/', '?', '#']).next()?;
        // Userinfo (`user:pass@host`) has no meaning here — reject it.
        if authority.contains('@') {
            return None;
        }
        let (host, port) = split_host_port(authority)?;
        if host.is_empty() {
            return None;
        }
        let port = match port {
            Some(port) => port.parse().ok()?,
            None => default_port,
        };
        Some(Self {
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// Does a `Host` header value address this host? A header without an
    /// explicit port means the scheme's default port, so it only matches
    /// when the configured port is 80 or 443.
    pub fn matches(&self, header: &str) -> bool {
        let Some((host, port)) = split_host_port(header) else {
            return false;
        };
        if !host.eq_ignore_ascii_case(&self.host) {
            return false;
        }
        match port {
            Some(port) => port.parse::<u16>().ok() == Some(self.port),
            None => self.port == 80 || self.port == 443,
        }
    }
}

/// Split `host[:port]`, accepting bracketed IPv6 literals (`[::1]:443`).
fn split_host_port(value: &str) -> Option<(&str, Option<&str>)> {
    if let Some(rest) = value.strip_prefix('[') {
        let (host, tail) = rest.split_once(']')?;
        let port = match tail {
            "" => None,
            _ => Some(tail.strip_prefix(':')?),
        };
        return Some((host, port));
    }
    // Unbracketed IPv6 or stray brackets are not a valid authority.
    if value.matches(':').count() > 1 || value.contains(']') {
        return None;
    }
    match value.split_once(':') {
        Some((host, port)) => Some((host, Some(port))),
        None => Some((value, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_https_url_defaults_to_port_443() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com").unwrap();
        assert_eq!(allowed.host, "backup.my-vehicles.com");
        assert_eq!(allowed.port, 443);
    }

    #[test]
    fn parse_http_url_defaults_to_port_80() {
        let allowed = AllowedHost::parse("http://backup.my-vehicles.com").unwrap();
        assert_eq!(allowed.port, 80);
    }

    #[test]
    fn parse_keeps_explicit_port_and_ignores_path() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com:8443/path").unwrap();
        assert_eq!(allowed.host, "backup.my-vehicles.com");
        assert_eq!(allowed.port, 8443);
    }

    #[test]
    fn parse_bare_host_defaults_to_https() {
        let allowed = AllowedHost::parse("backup.my-vehicles.com").unwrap();
        assert_eq!(allowed.port, 443);
    }

    #[test]
    fn parse_lowercases_host() {
        let allowed = AllowedHost::parse("https://Backup.My-Vehicles.COM").unwrap();
        assert_eq!(allowed.host, "backup.my-vehicles.com");
    }

    #[test]
    fn parse_rejects_invalid_values() {
        for value in [
            "",
            "ftp://backup.my-vehicles.com",
            "https://",
            "https://user:pass@backup.my-vehicles.com",
            "https://backup.my-vehicles.com:notaport",
            "https://backup.my-vehicles.com:99999",
        ] {
            assert!(
                AllowedHost::parse(value).is_none(),
                "expected {value:?} to be rejected"
            );
        }
    }

    #[test]
    fn matches_bare_host_and_explicit_default_port() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com").unwrap();
        assert!(allowed.matches("backup.my-vehicles.com"));
        assert!(allowed.matches("backup.my-vehicles.com:443"));
    }

    #[test]
    fn matches_is_case_insensitive() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com").unwrap();
        assert!(allowed.matches("BACKUP.MY-VEHICLES.COM"));
    }

    #[test]
    fn matches_rejects_ip_and_other_hosts() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com").unwrap();
        assert!(!allowed.matches("192.168.1.50:3000"));
        assert!(!allowed.matches("evil.example.com"));
        assert!(!allowed.matches("backup.my-vehicles.com.evil.com"));
    }

    #[test]
    fn matches_rejects_wrong_port() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com").unwrap();
        assert!(!allowed.matches("backup.my-vehicles.com:3000"));
    }

    #[test]
    fn custom_port_requires_explicit_port_in_header() {
        let allowed = AllowedHost::parse("https://backup.my-vehicles.com:8443").unwrap();
        assert!(allowed.matches("backup.my-vehicles.com:8443"));
        assert!(!allowed.matches("backup.my-vehicles.com"));
    }

    #[test]
    fn matches_bracketed_ipv6() {
        let allowed = AllowedHost::parse("https://[::1]:8443").unwrap();
        assert!(allowed.matches("[::1]:8443"));
        assert!(!allowed.matches("[::1]:3000"));
    }
}
