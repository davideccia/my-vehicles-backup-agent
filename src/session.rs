//! Session cookie for the browser dashboard (`/dashboard`).
//!
//! Token format: `{expiry_unix}.{hex HMAC-SHA256}`, keyed with
//! `DASHBOARD_PASSWORD` over the expiry string. Stateless: nothing is
//! stored server-side, so a logout only clears the cookie and a password
//! change invalidates every existing session.
//!
//! Verification recomputes the MAC from the token's own expiry substring
//! and compares the WHOLE rebuilt token in constant time (`subtle`). That
//! makes expiry canonicalisation irrelevant (leading zeros, `+`, spaces
//! all fail the comparison) and leaks nothing about the expected MAC.
//!
//! An empty password means the dashboard is disabled: `issue` returns
//! `None` and `verify` rejects everything. Never fail open.

use actix_web::cookie::{Cookie, CookieBuilder, SameSite, time::Duration};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

/// Name of the session cookie.
pub const COOKIE_NAME: &str = "dashboard_session";

/// Session lifetime: 7 days, also the cookie's `Max-Age`.
const MAX_AGE: Duration = Duration::seconds(7 * 24 * 60 * 60);

/// The cookie is scoped to the dashboard so it is never sent to the
/// machine-to-machine API (`/backup/*`, `/dashboard/stats`).
const COOKIE_PATH: &str = "/dashboard";

type HmacSha256 = Hmac<Sha256>;

/// Mint a token expiring 7 days after `now`. `None` when the password is
/// empty (dashboard disabled). `now` is a parameter so tests can exercise
/// expiry without touching the clock.
pub fn issue(password: &str, now: i64) -> Option<String> {
    if password.is_empty() {
        return None;
    }
    let expiry = (now + MAX_AGE.whole_seconds()).to_string();
    Some(format!("{expiry}.{}", mac_hex(password, &expiry)))
}

/// Is `token` a well-formed, unexpired token minted with this password?
pub fn verify(password: &str, token: &str, now: i64) -> bool {
    if password.is_empty() {
        return false;
    }
    let Some((expiry, _mac)) = token.split_once('.') else {
        return false;
    };
    let Ok(expiry_unix) = expiry.parse::<i64>() else {
        return false;
    };
    if expiry_unix <= now {
        return false;
    }
    // Rebuild from the token's own expiry substring, then compare the full
    // token: any tampering (expiry or MAC) breaks the constant-time compare.
    let expected = format!("{expiry}.{}", mac_hex(password, expiry));
    bool::from(expected.as_bytes().ct_eq(token.as_bytes()))
}

/// `Set-Cookie` for a fresh session.
///
/// Deliberately no `Secure` flag: TLS is terminated by the reverse proxy
/// and the agent also serves plain http on a LAN (README, Security), where
/// a `Secure` cookie would never be sent back and login could not work.
pub fn cookie(token: &str) -> Cookie<'static> {
    base_cookie(token.to_owned()).max_age(MAX_AGE).finish()
}

/// `Set-Cookie` that clears the session (logout).
pub fn expired_cookie() -> Cookie<'static> {
    base_cookie(String::new()).max_age(Duration::ZERO).finish()
}

fn base_cookie(value: String) -> CookieBuilder<'static> {
    Cookie::build(COOKIE_NAME, value)
        .path(COOKIE_PATH)
        .http_only(true)
        .same_site(SameSite::Lax)
}

/// Lowercase hex HMAC-SHA256 of `message` under `password`.
fn mac_hex(password: &str, message: &str) -> String {
    use std::fmt::Write as _;

    // HMAC accepts keys of any length, so this `Result` is always `Ok`.
    let mut mac = HmacSha256::new_from_slice(password.as_bytes())
        .expect("HMAC-SHA256 accepts a key of any length");
    mac.update(message.as_bytes());
    let digest = mac.finalize().into_bytes();

    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        // Writing to a String is infallible.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const WEEK: i64 = 7 * 24 * 60 * 60;
    const PASSWORD: &str = "correct horse battery staple";

    fn issued() -> String {
        issue(PASSWORD, NOW).expect("non-empty password must issue a token")
    }

    fn parts(token: &str) -> (String, String) {
        let (expiry, mac) = token.split_once('.').expect("issued token has a dot");
        (expiry.to_owned(), mac.to_owned())
    }

    #[test]
    fn issue_then_verify_roundtrips_at_issue_time() {
        assert!(verify(PASSWORD, &issued(), NOW));
    }

    #[test]
    fn issued_token_still_valid_six_days_later() {
        assert!(verify(PASSWORD, &issued(), NOW + 6 * 24 * 60 * 60));
    }

    #[test]
    fn issue_embeds_expiry_seven_days_after_now() {
        let (expiry, _) = parts(&issued());
        assert_eq!(expiry.parse::<i64>().unwrap(), NOW + WEEK);
    }

    #[test]
    fn verify_rejects_flipped_mac_hex_char() {
        let (expiry, mac) = parts(&issued());
        let last = mac.chars().last().unwrap();
        let flipped = if last == '0' { '1' } else { '0' };
        let tampered = format!("{expiry}.{}{flipped}", &mac[..mac.len() - 1]);
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_truncated_mac() {
        let (expiry, mac) = parts(&issued());
        let tampered = format!("{expiry}.{}", &mac[..mac.len() - 1]);
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_later_expiry_with_original_mac() {
        let (expiry, mac) = parts(&issued());
        let later = expiry.parse::<i64>().unwrap() + 1000;
        let tampered = format!("{later}.{mac}");
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_expiry_swapped_between_two_valid_tokens() {
        let (expiry_a, mac_a) = parts(&issued());
        let other = issue(PASSWORD, NOW + 1000).unwrap();
        let (expiry_b, mac_b) = parts(&other);
        // Each MAC is valid, but only for its own expiry string.
        assert!(!verify(PASSWORD, &format!("{expiry_a}.{mac_b}"), NOW));
        assert!(!verify(PASSWORD, &format!("{expiry_b}.{mac_a}"), NOW));
    }

    #[test]
    fn verify_accepts_token_one_second_before_expiry() {
        assert!(verify(PASSWORD, &issued(), NOW + WEEK - 1));
    }

    #[test]
    fn verify_rejects_token_exactly_at_expiry() {
        // The check is `expiry > now`, so equality is already expired.
        assert!(!verify(PASSWORD, &issued(), NOW + WEEK));
    }

    #[test]
    fn verify_rejects_token_one_second_past_expiry() {
        assert!(!verify(PASSWORD, &issued(), NOW + WEEK + 1));
    }

    #[test]
    fn verify_rejects_token_minted_with_other_password() {
        assert!(!verify("another password", &issued(), NOW));
    }

    #[test]
    fn issue_returns_none_when_password_empty() {
        assert!(issue("", NOW).is_none());
    }

    #[test]
    fn verify_rejects_everything_when_password_empty() {
        // Fail closed: even a token minted with a real password, and the
        // empty token, must not verify against an unset password.
        for token in ["", &issued(), "abc", "123.deadbeef"] {
            assert!(!verify("", token, NOW), "expected {token:?} to be rejected");
        }
    }

    #[test]
    fn verify_rejects_garbage_tokens() {
        let (expiry, mac) = parts(&issued());
        let huge = "a".repeat(100_000);
        for token in [
            String::new(),
            "abc".to_owned(),
            "123".to_owned(),
            "123.".to_owned(),
            ".deadbeef".to_owned(),
            format!("not-a-number.{mac}"),
            format!("{expiry}.{mac}.extra"),
            format!("{expiry}.{huge}"),
            format!("{huge}.{mac}"),
        ] {
            assert!(
                !verify(PASSWORD, &token, NOW),
                "expected {token:?} to be rejected"
            );
        }
    }

    #[test]
    fn verify_rejects_uppercase_hex_mac() {
        let (expiry, mac) = parts(&issued());
        let tampered = format!("{expiry}.{}", mac.to_uppercase());
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_leading_zero_expiry() {
        // Numerically equal, but the whole-token comparison is byte-exact.
        let (expiry, mac) = parts(&issued());
        let tampered = format!("0{expiry}.{mac}");
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_plus_prefixed_expiry() {
        // `+N` parses to the same i64, yet must fail the byte-exact compare.
        let (expiry, mac) = parts(&issued());
        let tampered = format!("+{expiry}.{mac}");
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn verify_rejects_expiry_overflowing_i64() {
        let (_, mac) = parts(&issued());
        let overflow = i128::from(i64::MAX) + 1;
        let tampered = format!("{overflow}.{mac}");
        assert!(!verify(PASSWORD, &tampered, NOW));
    }

    #[test]
    fn cookie_uses_session_name_and_token_value() {
        let token = issued();
        let c = cookie(&token);
        assert_eq!(c.name(), COOKIE_NAME);
        assert_eq!(c.value(), token);
    }

    #[test]
    fn cookie_is_http_only_lax_and_scoped_to_dashboard() {
        let c = cookie(&issued());
        assert_eq!(c.http_only(), Some(true));
        assert_eq!(c.same_site(), Some(SameSite::Lax));
        assert_eq!(c.path(), Some("/dashboard"));
    }

    #[test]
    fn cookie_max_age_is_seven_days() {
        assert_eq!(cookie(&issued()).max_age(), Some(Duration::seconds(WEEK)));
    }

    #[test]
    fn cookie_has_no_secure_flag_for_lan_http() {
        // No `Secure` on purpose: TLS terminates at the reverse proxy and
        // plain http on the LAN must still round-trip the cookie.
        assert_ne!(cookie(&issued()).secure(), Some(true));
    }

    #[test]
    fn expired_cookie_clears_value_with_zero_max_age() {
        let c = expired_cookie();
        assert_eq!(c.value(), "");
        assert_eq!(c.max_age(), Some(Duration::ZERO));
    }

    #[test]
    fn expired_cookie_keeps_session_name_path_and_flags() {
        let c = expired_cookie();
        assert_eq!(c.name(), COOKIE_NAME);
        assert_eq!(c.path(), Some("/dashboard"));
        assert_eq!(c.http_only(), Some(true));
        assert_eq!(c.same_site(), Some(SameSite::Lax));
    }
}
