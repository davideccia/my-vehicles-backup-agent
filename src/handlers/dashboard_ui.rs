//! Browser dashboard (`/dashboard`): password-protected, server-rendered
//! HTML showing how many rows each of the five tables has.
//!
//! Registered inside a scope in `lib.rs` (host gate only — no API key, no
//! version gate: those are for the machine-to-machine API). An empty
//! `DASHBOARD_PASSWORD` disables the dashboard: all three routes answer an
//! empty 404, indistinguishable from a route that does not exist. Never
//! fail open.
//!
//! No new middleware: `index` validates the session cookie itself and
//! serves the login form (200) when it is missing or invalid — the correct
//! UX for a browser flow, not a 401 JSON.

use std::sync::Arc;

use actix_web::http::header;
use actix_web::{HttpRequest, HttpResponse, web};
use subtle::ConstantTimeEq;

use crate::config::Config;
use crate::error::ApiError;
use crate::session;
use crate::store::Store;

/// Body of `POST /dashboard/login` (`application/x-www-form-urlencoded`).
#[derive(serde::Deserialize)]
pub struct LoginForm {
    password: String,
}

/// GET `/dashboard`: valid cookie → counts page; otherwise the login form.
pub async fn index(
    req: HttpRequest,
    config: web::Data<Config>,
    store: web::Data<Arc<dyn Store>>,
) -> Result<HttpResponse, ApiError> {
    if config.dashboard_password.is_empty() {
        return Ok(HttpResponse::NotFound().finish());
    }

    let now = chrono::Utc::now().timestamp();
    let signed_in = req
        .cookie(session::COOKIE_NAME)
        .is_some_and(|cookie| session::verify(&config.dashboard_password, cookie.value(), now));
    if !signed_in {
        return Ok(html(login_page(None)));
    }

    // Same five counters as `GET /dashboard/stats`; any store failure maps
    // to 500 `internal_error` via `From<StoreError>`.
    let vehicles = store.count_vehicles().await?;
    let refuels = store.count_vehicle_refuels().await?;
    let service_types = store.count_vehicle_service_types().await?;
    let services = store.count_vehicle_services().await?;
    let service_reminders = store.count_vehicle_service_reminders().await?;
    Ok(html(counts_page(
        vehicles,
        refuels,
        service_types,
        services,
        service_reminders,
    )))
}

/// POST `/dashboard/login`: correct password → 303 to `/dashboard` with a
/// session cookie; wrong password → 401 login form with an error, no cookie.
pub async fn login(config: web::Data<Config>, form: web::Form<LoginForm>) -> HttpResponse {
    if config.dashboard_password.is_empty() {
        return HttpResponse::NotFound().finish();
    }

    // Constant-time compare, like the `x-api-key` gate; an empty submitted
    // password is always rejected.
    let submitted = &form.password;
    let correct = !submitted.is_empty()
        && bool::from(
            submitted
                .as_bytes()
                .ct_eq(config.dashboard_password.as_bytes()),
        );
    if !correct {
        return HttpResponse::Unauthorized()
            .content_type("text/html; charset=utf-8")
            .body(login_page(Some("Wrong password.")));
    }

    let now = chrono::Utc::now().timestamp();
    let Some(token) = session::issue(&config.dashboard_password, now) else {
        return HttpResponse::NotFound().finish();
    };
    HttpResponse::SeeOther()
        .insert_header((header::LOCATION, "/dashboard"))
        .cookie(session::cookie(&token))
        .finish()
}

/// POST `/dashboard/logout`: clears the session cookie and redirects to
/// `/dashboard`. No valid cookie is required to log out.
pub async fn logout(config: web::Data<Config>) -> HttpResponse {
    if config.dashboard_password.is_empty() {
        return HttpResponse::NotFound().finish();
    }
    HttpResponse::SeeOther()
        .insert_header((header::LOCATION, "/dashboard"))
        .cookie(session::expired_cookie())
        .finish()
}

fn html(body: String) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(body)
}

// Brand: M-tornante family (brand/README.md, brand/guidelines.md). Palette
// ink #1E2A30 / cream #F1EEE8 / amber #F2A93B, flat surfaces — no gradients,
// shadows or glow. Amber is only ever a fill carrying ink (7.4:1); as text
// on cream it would be 1.7:1, so it is never used that way.
//
// The two marks below are the kit's approved variants (symbol/backup-agent-
// ink.svg and -reversed.svg), inlined verbatim except for the CSS class and
// a unique title id: the page makes zero external requests. Space Grotesk
// lives in the kit's outlined lockups; shipping the font here would add
// ~100 KB to every response, so UI text uses the system stack and the brand
// carries the wordmark.
const LOGO_INK: &str = r##"<svg class="logo logo-ink" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" role="img" aria-labelledby="logo-ink-title"><title id="logo-ink-title">My Vehicles Backup Agent</title><g transform="translate(-6,-10)"><g transform="translate(105,105) scale(0.8) translate(-128,-128)"><path fill="#1E2A30" fill-rule="nonzero" d="M76,194 L76,62 A18,18 0 0 0 40,62 L40,194 A18,18 0 0 0 76,194 Z M44.04,73.36 L114.04,159.36 A18,18 0 0 0 141.96,136.64 L71.96,50.64 A18,18 0 0 0 44.04,73.36 Z M141.96,159.36 L211.96,73.36 A18,18 0 0 0 184.04,50.64 L114.04,136.64 A18,18 0 0 0 141.96,159.36 Z M180,62 L180,194 A18,18 0 0 0 216,194 L216,62 A18,18 0 0 0 180,62 Z M63,158 L53,158 L53,136 L63,136 Z M63,120 L53,120 L53,98 L63,98 Z M70.18,84.89 L77.94,78.58 L91.83,95.64 L84.07,101.95 Z M94.17,114.36 L101.93,108.05 L115.82,125.11 L108.06,131.42 Z M147.94,131.42 L140.18,125.11 L154.07,108.05 L161.83,114.36 Z M171.93,101.95 L164.17,95.64 L178.06,78.58 L185.82,84.89 Z M193,98 L203,98 L203,120 L193,120 Z M193,136 L203,136 L203,158 L193,158 Z"/></g><rect x="150" y="150" width="86" height="86" rx="18" fill="#F2A93B"/><g fill="none" stroke="#1E2A30" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="193" cy="172" rx="24" ry="8"/><path d="M169,172 L169,214 A24,8 0 0 0 217,214 L217,172"/><path d="M169,186 A24,8 0 0 0 217,186"/><path d="M169,200 A24,8 0 0 0 217,200"/></g></g></svg>"##;

const LOGO_REVERSED: &str = r##"<svg class="logo logo-reversed" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" role="img" aria-labelledby="logo-reversed-title"><title id="logo-reversed-title">My Vehicles Backup Agent</title><g transform="translate(-6,-10)"><g transform="translate(105,105) scale(0.8) translate(-128,-128)"><path fill="#F1EEE8" fill-rule="nonzero" d="M76,194 L76,62 A18,18 0 0 0 40,62 L40,194 A18,18 0 0 0 76,194 Z M44.04,73.36 L114.04,159.36 A18,18 0 0 0 141.96,136.64 L71.96,50.64 A18,18 0 0 0 44.04,73.36 Z M141.96,159.36 L211.96,73.36 A18,18 0 0 0 184.04,50.64 L114.04,136.64 A18,18 0 0 0 141.96,159.36 Z M180,62 L180,194 A18,18 0 0 0 216,194 L216,62 A18,18 0 0 0 180,62 Z M63,158 L53,158 L53,136 L63,136 Z M63,120 L53,120 L53,98 L63,98 Z M70.18,84.89 L77.94,78.58 L91.83,95.64 L84.07,101.95 Z M94.17,114.36 L101.93,108.05 L115.82,125.11 L108.06,131.42 Z M147.94,131.42 L140.18,125.11 L154.07,108.05 L161.83,114.36 Z M171.93,101.95 L164.17,95.64 L178.06,78.58 L185.82,84.89 Z M193,98 L203,98 L203,120 L193,120 Z M193,136 L203,136 L203,158 L193,158 Z"/></g><rect x="150" y="150" width="86" height="86" rx="18" fill="#F2A93B"/><g fill="none" stroke="#1E2A30" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="193" cy="172" rx="24" ry="8"/><path d="M169,172 L169,214 A24,8 0 0 0 217,214 L217,172"/><path d="M169,186 A24,8 0 0 0 217,186"/><path d="M169,200 A24,8 0 0 0 217,200"/></g></g></svg>"##;

/// kit/web/favicon.svg as a data URI: no /favicon.ico request, no asset to
/// serve.
const FAVICON: &str = "data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22 viewBox=%220 0 256 256%22 width=%22256%22 height=%22256%22%3E%3Ctitle%3EMy Vehicles Backup Agent%3C/title%3E%3Cg transform=%22translate(5.12 5.12) scale(0.96)%22%3E%3Crect x=%220%22 y=%220%22 width=%22256%22 height=%22256%22 fill=%22%231E2A30%22/%3E%3Cg transform=%22translate(-6,-10)%22%3E%3Cg transform=%22translate(105,105) scale(0.8) translate(-128,-128)%22%3E%3Cpath fill=%22%23F1EEE8%22 fill-rule=%22nonzero%22 d=%22M79,194 L79,62 A21,21 0 0 0 37,62 L37,194 A21,21 0 0 0 79,194 Z M41.71,75.26 L111.71,161.26 A21,21 0 0 0 144.29,134.74 L74.29,48.74 A21,21 0 0 0 41.71,75.26 Z M144.29,161.26 L214.29,75.26 A21,21 0 0 0 181.71,48.74 L111.71,134.74 A21,21 0 0 0 144.29,161.26 Z M177,62 L177,194 A21,21 0 0 0 219,194 L219,62 A21,21 0 0 0 177,62 Z%22/%3E%3C/g%3E%3Crect x=%22150%22 y=%22150%22 width=%2286%22 height=%2286%22 rx=%2218%22 fill=%22%23F2A93B%22/%3E%3C/g%3E%3C/g%3E%3C/svg%3E";

/// Inline SVG alert icon (stroke follows the text colour, so it works in
/// both themes). Decorative: the message next to it carries the meaning.
const ALERT_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>"#;

// Text pairs measured at >= 4.5:1 and field borders at >= 3:1 in both
// themes; the low-contrast --line is only a decorative separator.
const STYLE: &str = r#"
:root{color-scheme:light dark;--bg:#F1EEE8;--surface:#FFFFFF;--text:#1E2A30;--muted:#5C6B72;--line:#D9D3C7;--field-line:#8C867A;--accent:#F2A93B;--tint:rgba(242,169,59,.10);--btn-bg:#1E2A30;--btn-text:#F1EEE8;--btn-bg-hover:#2C3E46;--focus:#1E2A30}
@media (prefers-color-scheme:dark){:root{--bg:#1E2A30;--surface:#26343B;--text:#F1EEE8;--muted:#A7B3B8;--line:#3C4C55;--field-line:#7C8A91;--tint:rgba(242,169,59,.14);--btn-bg:#F2A93B;--btn-text:#1E2A30;--btn-bg-hover:#F6BC63;--focus:#F2A93B}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:16px/1.5 system-ui,-apple-system,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;-webkit-text-size-adjust:100%}
main{max-width:40rem;margin:0 auto;padding:clamp(1.5rem,5vw,3rem) clamp(1rem,4vw,1.5rem) 3rem}
header{margin-bottom:1.75rem}
.logo{width:44px;height:44px;display:block}
.logo-reversed{display:none}
@media (prefers-color-scheme:dark){.logo-ink{display:none}.logo-reversed{display:block}}
h1{margin:0 0 .375rem;font-size:clamp(1.375rem,4vw,1.625rem);line-height:1.25;letter-spacing:-.01em;font-weight:600}
.lede{margin:0 0 1.5rem;color:var(--muted);font-size:.9375rem}
.panel{background:var(--surface);border:1px solid var(--line);border-radius:12px;overflow:hidden}
.card{padding:clamp(1.25rem,4vw,1.75rem)}
table{width:100%;border-collapse:collapse}
th,td{padding:.75rem clamp(.75rem,3vw,1.125rem);text-align:left;border-top:1px solid var(--line)}
thead th{border-top:0;font-size:.75rem;font-weight:600;letter-spacing:.08em;text-transform:uppercase;color:var(--muted)}
thead th:last-child{text-align:right}
tbody th{font-weight:500;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.9375rem;overflow-wrap:anywhere}
tbody tr:hover{background:var(--tint)}
td{text-align:right;font-weight:600;font-variant-numeric:tabular-nums}
label{display:block;margin-bottom:.375rem;font-size:.9375rem;font-weight:600}
input[type=password]{width:100%;min-height:44px;padding:.625rem .75rem;font:inherit;color:var(--text);background:var(--bg);border:1px solid var(--field-line);border-radius:8px}
.error{display:flex;gap:.5rem;margin:.75rem 0 0;padding:.75rem;border-left:3px solid var(--accent);border-radius:0 8px 8px 0;background:var(--tint);font-size:.9375rem}
.error svg{width:20px;height:20px;flex:none;margin-top:.125rem}
.actions{display:flex;flex-wrap:wrap;gap:.75rem;margin-top:1.5rem}
.actions form{margin:0}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:.625rem 1.125rem;border:1px solid transparent;border-radius:8px;font:inherit;font-weight:600;text-decoration:none;cursor:pointer;transition:background-color .15s ease,border-color .15s ease}
.btn-primary{background:var(--btn-bg);color:var(--btn-text)}
.btn-primary:hover{background:var(--btn-bg-hover)}
.btn-secondary{background:transparent;color:var(--text);border-color:var(--field-line)}
.btn-secondary:hover{border-color:var(--text)}
.btn-block{width:100%;margin-top:1.25rem}
:focus-visible{outline:2px solid var(--focus);outline-offset:2px}
.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
@media (prefers-reduced-motion:reduce){*{transition:none!important}}
"#;

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"theme-color\" content=\"#F1EEE8\" media=\"(prefers-color-scheme: light)\">\n\
         <meta name=\"theme-color\" content=\"#1E2A30\" media=\"(prefers-color-scheme: dark)\">\n\
         <link rel=\"icon\" href=\"{FAVICON}\">\n\
         <title>{title}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n\
         <header>{LOGO_INK}{LOGO_REVERSED}</header>\n\
         {body}\n</main>\n</body>\n</html>\n"
    )
}

/// `error` must be a static literal: nothing request-derived may ever be
/// interpolated into the HTML (the submitted password is never echoed).
fn login_page(error: Option<&str>) -> String {
    // The error sits directly under the field and is wired to it with
    // aria-describedby, so it is announced and findable, not just coloured.
    let (error_html, error_attrs) = match error {
        Some(message) => (
            format!(
                "<p class=\"error\" id=\"password-error\" role=\"alert\">{ALERT_ICON}\
                 <span>{message}</span></p>\n"
            ),
            " aria-describedby=\"password-error\" aria-invalid=\"true\"",
        ),
        None => (String::new(), ""),
    };
    let body = format!(
        "<h1>Sign in</h1>\n\
         <p class=\"lede\">Enter the dashboard password to see the backup row counts.</p>\n\
         <form class=\"panel card\" method=\"post\" action=\"/dashboard/login\">\n\
         <label for=\"password\">Password</label>\n\
         <input id=\"password\" name=\"password\" type=\"password\" \
         autocomplete=\"current-password\" autofocus required{error_attrs}>\n\
         {error_html}\
         <button class=\"btn btn-primary btn-block\" type=\"submit\">Sign in</button>\n\
         </form>"
    );
    page("Sign in · My Vehicles Backup Agent", &body)
}

fn counts_page(
    vehicles: i64,
    refuels: i64,
    service_types: i64,
    services: i64,
    service_reminders: i64,
) -> String {
    let body = format!(
        "<h1>Row counts</h1>\n\
         <p class=\"lede\">Rows currently stored in the backup database.</p>\n\
         <div class=\"panel\">\n\
         <table>\n\
         <caption class=\"sr-only\">Number of rows stored per table</caption>\n\
         <thead><tr><th scope=\"col\">Table</th><th scope=\"col\">Rows</th></tr></thead>\n\
         <tbody>\n\
         <tr><th scope=\"row\">vehicles</th><td>{vehicles}</td></tr>\n\
         <tr><th scope=\"row\">vehicle_refuels</th><td>{refuels}</td></tr>\n\
         <tr><th scope=\"row\">vehicle_service_types</th><td>{service_types}</td></tr>\n\
         <tr><th scope=\"row\">vehicle_services</th><td>{services}</td></tr>\n\
         <tr><th scope=\"row\">vehicle_service_reminders</th><td>{service_reminders}</td></tr>\n\
         </tbody>\n\
         </table>\n\
         </div>\n\
         <div class=\"actions\">\n\
         <a class=\"btn btn-primary\" href=\"/dashboard\">Refresh</a>\n\
         <form method=\"post\" action=\"/dashboard/logout\">\n\
         <button class=\"btn btn-secondary\" type=\"submit\">Log out</button>\n\
         </form>\n\
         </div>"
    );
    page("Row counts · My Vehicles Backup Agent", &body)
}

#[cfg(test)]
mod tests {
    use actix_web::dev::ServiceResponse;
    use actix_web::http::{StatusCode, header};
    use actix_web::test::{TestRequest, call_service, init_service, read_body, read_body_json};
    use actix_web::web;
    use serde_json::json;

    use super::*;
    use crate::config::AllowedHost;
    // The mock is `#[cfg(test)] pub(crate)` in backup.rs, so these tests
    // must stay in-file (not usable from tests/).
    use crate::handlers::backup::mock::{Counts, MockStore};

    const PASSWORD: &str = "correct horse";

    fn config(password: &str) -> Config {
        Config {
            api_key: "secret".into(),
            dashboard_password: password.to_owned(),
            host: "0.0.0.0".into(),
            port: 3000,
            db_path: "test.sqlite".into(),
            allowed_host: None,
        }
    }

    // Build the app through the real wiring so registration order is part
    // of what these tests exercise.
    async fn call(config: Config, store: MockStore, req: TestRequest) -> ServiceResponse {
        let app = init_service(crate::configure_app(
            web::Data::new(config),
            web::Data::new(Arc::new(store) as Arc<dyn Store>),
        ))
        .await;
        call_service(&app, req.to_request()).await
    }

    /// `form_password` is the already-urlencoded form value (`+` = space).
    fn login_request(form_password: &str) -> TestRequest {
        TestRequest::post()
            .uri("/dashboard/login")
            .insert_header((header::CONTENT_TYPE, "application/x-www-form-urlencoded"))
            .set_payload(format!("password={form_password}"))
    }

    fn cookie_request(token: &str) -> TestRequest {
        TestRequest::get()
            .uri("/dashboard")
            .insert_header((header::COOKIE, format!("{}={token}", session::COOKIE_NAME)))
    }

    fn session_set_cookie(resp: &ServiceResponse) -> Option<String> {
        resp.headers()
            .get_all(header::SET_COOKIE)
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&format!("{}=", session::COOKIE_NAME)))
            .map(str::to_owned)
    }

    fn cookie_value(set_cookie: &str) -> &str {
        set_cookie
            .split(';')
            .next()
            .and_then(|pair| pair.strip_prefix("dashboard_session="))
            .unwrap_or("")
    }

    async fn body_string(resp: ServiceResponse) -> String {
        String::from_utf8(read_body(resp).await.to_vec()).unwrap()
    }

    fn mint(password: &str, offset_seconds: i64) -> String {
        session::issue(password, chrono::Utc::now().timestamp() + offset_seconds).unwrap()
    }

    #[actix_web::test]
    async fn disabled_dashboard_answers_empty_404_on_all_three_routes() {
        for req in [
            TestRequest::get().uri("/dashboard"),
            login_request("correct+horse"),
            TestRequest::post().uri("/dashboard/logout"),
        ] {
            let resp = call(config(""), MockStore::new(), req).await;
            assert_eq!(resp.status(), StatusCode::NOT_FOUND);
            assert!(session_set_cookie(&resp).is_none());
            assert!(read_body(resp).await.is_empty());
        }
    }

    #[actix_web::test]
    async fn index_without_cookie_serves_login_form() {
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            TestRequest::get().uri("/dashboard"),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        let body = body_string(resp).await;
        assert!(body.contains("type=\"password\""));
        assert!(body.contains("action=\"/dashboard/login\""));
    }

    #[actix_web::test]
    async fn login_with_wrong_password_returns_401_form_without_cookie() {
        let resp = call(config(PASSWORD), MockStore::new(), login_request("wrong")).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        assert!(session_set_cookie(&resp).is_none());
        let body = body_string(resp).await;
        assert!(body.contains("Wrong password."));
        assert!(body.contains("action=\"/dashboard/login\""));
    }

    #[actix_web::test]
    async fn login_with_empty_password_returns_401_without_cookie() {
        let resp = call(config(PASSWORD), MockStore::new(), login_request("")).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        assert!(session_set_cookie(&resp).is_none());
    }

    #[actix_web::test]
    async fn login_with_correct_password_redirects_and_sets_session_cookie() {
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            login_request("correct+horse"),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        assert_eq!(resp.headers().get(header::LOCATION).unwrap(), "/dashboard");
        let set_cookie = session_set_cookie(&resp).expect("session cookie");
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Lax"));
        assert!(set_cookie.contains("Path=/dashboard"));
        assert!(set_cookie.contains("Max-Age=604800"));
        assert!(session::verify(
            PASSWORD,
            cookie_value(&set_cookie),
            chrono::Utc::now().timestamp()
        ));
    }

    #[actix_web::test]
    async fn login_then_index_shows_all_five_counts() {
        let mut store = MockStore::new();
        store.counts = Counts {
            vehicles: 2,
            refuels: 17,
            services: 4,
            service_types: 6,
            service_reminders: 3,
        };
        let app = init_service(crate::configure_app(
            web::Data::new(config(PASSWORD)),
            web::Data::new(Arc::new(store) as Arc<dyn Store>),
        ))
        .await;

        let resp = call_service(&app, login_request("correct+horse").to_request()).await;
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        let set_cookie = session_set_cookie(&resp).expect("session cookie");
        let token = cookie_value(&set_cookie).to_owned();

        let resp = call_service(&app, cookie_request(&token).to_request()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_string(resp).await;
        for table in [
            "vehicles",
            "vehicle_refuels",
            "vehicle_service_types",
            "vehicle_services",
            "vehicle_service_reminders",
        ] {
            assert!(body.contains(table), "missing table {table}");
        }
        for count in [
            "<td>2</td>",
            "<td>17</td>",
            "<td>4</td>",
            "<td>6</td>",
            "<td>3</td>",
        ] {
            assert!(body.contains(count), "missing count cell {count}");
        }
        assert!(body.contains("action=\"/dashboard/logout\""));
    }

    #[actix_web::test]
    async fn index_with_tampered_cookie_serves_login_form() {
        let token = mint(PASSWORD, 0);
        // Flip the last MAC hex digit.
        let mut tampered = token.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == '0' { '1' } else { '0' });
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            cookie_request(&tampered),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_string(resp).await;
        assert!(body.contains("type=\"password\""));
        assert!(!body.contains("<table>"));
    }

    #[actix_web::test]
    async fn index_with_expired_cookie_serves_login_form() {
        let token = mint(PASSWORD, -8 * 24 * 60 * 60);
        let resp = call(config(PASSWORD), MockStore::new(), cookie_request(&token)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_string(resp).await;
        assert!(body.contains("type=\"password\""));
        assert!(!body.contains("<table>"));
    }

    #[actix_web::test]
    async fn logout_redirects_and_clears_the_cookie() {
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            TestRequest::post().uri("/dashboard/logout"),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        assert_eq!(resp.headers().get(header::LOCATION).unwrap(), "/dashboard");
        let set_cookie = session_set_cookie(&resp).expect("clearing cookie");
        assert!(set_cookie.contains("Max-Age=0"));
        assert_eq!(cookie_value(&set_cookie), "");
    }

    #[actix_web::test]
    async fn index_with_failing_store_returns_500_internal_error() {
        let token = mint(PASSWORD, 0);
        let resp = call(
            config(PASSWORD),
            MockStore::failing(),
            cookie_request(&token),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            read_body_json::<serde_json::Value, _>(resp).await,
            json!({"error": "internal_error"})
        );
    }

    // Ordering regression: the `/dashboard` scope is a prefix match, so it
    // must not swallow the frozen `/dashboard/stats` JSON API registered
    // before it.
    #[actix_web::test]
    async fn dashboard_scope_coexists_with_frozen_stats_api() {
        let mut store = MockStore::new();
        store.counts = Counts {
            vehicles: 2,
            refuels: 17,
            services: 4,
            service_types: 6,
            service_reminders: 3,
        };
        let app = init_service(crate::configure_app(
            web::Data::new(config(PASSWORD)),
            web::Data::new(Arc::new(store) as Arc<dyn Store>),
        ))
        .await;

        let req = TestRequest::get()
            .uri("/dashboard/stats?version=6")
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            read_body_json::<serde_json::Value, _>(resp).await,
            json!({"error": "unauthorized"})
        );

        let req = TestRequest::get()
            .uri("/dashboard/stats?version=6")
            .insert_header(("x-api-key", "secret"))
            .to_request();
        let resp = call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            read_body_json::<serde_json::Value, _>(resp).await,
            json!({"data": {
                "vehicles": 2,
                "refuels": 17,
                "services": 4,
                "service_types": 6,
                "service_reminders": 3,
            }})
        );

        let resp = call_service(&app, TestRequest::get().uri("/dashboard").to_request()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_string(resp).await;
        assert!(body.contains("type=\"password\""));
    }

    #[actix_web::test]
    async fn host_gate_applies_to_dashboard() {
        let mut cfg = config(PASSWORD);
        cfg.allowed_host = Some(AllowedHost::parse("https://backup.my-vehicles.com").unwrap());

        let req = TestRequest::get()
            .uri("/dashboard")
            .insert_header((header::HOST, "192.168.1.50:3000"));
        let resp = call(cfg.clone(), MockStore::new(), req).await;
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            read_body_json::<serde_json::Value, _>(resp).await,
            json!({"error": "forbidden"})
        );

        let req = TestRequest::get()
            .uri("/dashboard")
            .insert_header((header::HOST, "backup.my-vehicles.com"));
        let resp = call(cfg, MockStore::new(), req).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_string(resp).await;
        assert!(body.contains("type=\"password\""));
    }

    // ---- Phase 4: design invariants ----

    async fn counts_html() -> String {
        let mut store = MockStore::new();
        store.counts = Counts {
            vehicles: 2,
            refuels: 17,
            services: 4,
            service_types: 6,
            service_reminders: 3,
        };
        let token = mint(PASSWORD, 0);
        let resp = call(config(PASSWORD), store, cookie_request(&token)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        body_string(resp).await
    }

    async fn login_html() -> String {
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            TestRequest::get().uri("/dashboard"),
        )
        .await;
        body_string(resp).await
    }

    #[actix_web::test]
    async fn pages_make_no_external_requests() {
        for body in [login_html().await, counts_html().await] {
            assert!(!body.contains("<script"));
            assert!(!body.contains("@import"));
            assert!(!body.contains("src="));
            assert!(!body.contains("https://"));
            assert!(!body.contains("url(http"));
            // The only http:// strings are SVG namespaces (inline and in the
            // percent-encoded favicon), never fetches.
            assert_eq!(
                body.matches("http://").count(),
                body.matches("xmlns=\"http://").count() + body.matches("xmlns=%22http://").count()
            );
            assert!(body.contains("href=\"data:image/svg+xml,"));
        }
    }

    #[actix_web::test]
    async fn pages_are_responsive_and_theme_aware() {
        for body in [login_html().await, counts_html().await] {
            assert!(body.contains("name=\"viewport\""));
            assert!(body.contains("width=device-width, initial-scale=1"));
            assert!(body.contains("prefers-color-scheme:dark"));
            assert!(body.contains("prefers-reduced-motion:reduce"));
            assert!(body.contains("name=\"color-scheme\" content=\"light dark\""));
        }
    }

    #[actix_web::test]
    async fn pages_carry_the_brand_mark_and_palette() {
        for body in [login_html().await, counts_html().await] {
            // Both approved kit variants, switched by prefers-color-scheme.
            assert!(body.contains("class=\"logo logo-ink\""));
            assert!(body.contains("class=\"logo logo-reversed\""));
            assert!(body.contains("viewBox=\"0 0 256 256\""));
            for colour in ["#1E2A30", "#F1EEE8", "#F2A93B"] {
                assert!(body.contains(colour), "missing brand colour {colour}");
            }
            // Flat brand language: no gradients or shadows anywhere.
            assert!(!body.contains("gradient"));
            assert!(!body.contains("box-shadow"));
            assert!(!body.contains("text-shadow"));
        }
    }

    #[actix_web::test]
    async fn login_field_is_labelled_and_password_manager_friendly() {
        let body = login_html().await;
        assert!(body.contains("<label for=\"password\">Password</label>"));
        assert!(body.contains("id=\"password\""));
        assert!(body.contains("type=\"password\""));
        assert!(body.contains("autocomplete=\"current-password\""));
        assert!(body.contains("autofocus"));
        // No error yet: no stale aria-invalid/describedby on a fresh form.
        assert!(!body.contains("aria-invalid"));
        assert!(!body.contains("password-error"));
    }

    #[actix_web::test]
    async fn wrong_password_error_is_inline_and_linked_to_the_field() {
        let resp = call(config(PASSWORD), MockStore::new(), login_request("wrong")).await;
        let body = body_string(resp).await;
        assert!(body.contains("id=\"password-error\" role=\"alert\""));
        assert!(body.contains("aria-describedby=\"password-error\""));
        assert!(body.contains("aria-invalid=\"true\""));
        assert!(body.contains("Wrong password."));
        // The error is under the input, not above the form.
        let input = body.find("id=\"password\"").unwrap();
        let error = body.find("id=\"password-error\"").unwrap();
        assert!(input < error);
    }

    #[actix_web::test]
    async fn submitted_password_is_never_echoed() {
        let resp = call(
            config(PASSWORD),
            MockStore::new(),
            login_request("%3Cscript%3Ealert(1)%3C%2Fscript%3E"),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let body = body_string(resp).await;
        assert!(!body.contains("alert(1)"));
        assert!(!body.contains("<script"));
    }

    #[actix_web::test]
    async fn counts_table_has_column_and_row_headers() {
        let body = counts_html().await;
        assert!(body.contains("<caption class=\"sr-only\">"));
        assert!(body.contains("<th scope=\"col\">Table</th>"));
        assert!(body.contains("<th scope=\"col\">Rows</th>"));
        assert!(body.contains("<th scope=\"row\">vehicles</th>"));
        assert!(body.contains("<th scope=\"row\">vehicle_service_reminders</th>"));
        assert!(body.contains("href=\"/dashboard\">Refresh</a>"));
    }
}
