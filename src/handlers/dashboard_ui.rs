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

// Minimal placeholder styling; Phase 4 replaces it with the M-tornante
// brand design. No external assets, no JS.
const STYLE: &str = "\
body{font-family:system-ui,sans-serif;margin:0;background:#f6f7f9;color:#1c2430}\
main{max-width:32rem;margin:2rem auto;padding:0 1rem}\
h1{font-size:1.4rem}\
table{border-collapse:collapse;width:100%;background:#fff}\
th,td{border:1px solid #d5dae2;padding:.5rem .75rem;text-align:left}\
th:last-child,td:last-child{text-align:right}\
label{display:block}\
input,button{font:inherit;padding:.5rem .75rem}\
input{display:block;width:100%;box-sizing:border-box;margin:.25rem 0 .75rem}\
.error{color:#b3261e}\
form{margin:1rem 0}";

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n\
         {body}\n</main>\n</body>\n</html>\n"
    )
}

/// `error` must be a static literal: nothing request-derived may ever be
/// interpolated into the HTML (the submitted password is never echoed).
fn login_page(error: Option<&str>) -> String {
    let error_html = error
        .map(|message| format!("<p class=\"error\" role=\"alert\">{message}</p>\n"))
        .unwrap_or_default();
    let body = format!(
        "<h1>My Vehicles backup</h1>\n\
         {error_html}\
         <form method=\"post\" action=\"/dashboard/login\">\n\
         <label for=\"password\">Password</label>\n\
         <input id=\"password\" type=\"password\" name=\"password\" \
         autocomplete=\"current-password\" autofocus required>\n\
         <button type=\"submit\">Sign in</button>\n\
         </form>"
    );
    page("Dashboard login", &body)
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
         <table>\n\
         <thead><tr><th>Table</th><th>Rows</th></tr></thead>\n\
         <tbody>\n\
         <tr><td>vehicles</td><td>{vehicles}</td></tr>\n\
         <tr><td>vehicle_refuels</td><td>{refuels}</td></tr>\n\
         <tr><td>vehicle_service_types</td><td>{service_types}</td></tr>\n\
         <tr><td>vehicle_services</td><td>{services}</td></tr>\n\
         <tr><td>vehicle_service_reminders</td><td>{service_reminders}</td></tr>\n\
         </tbody>\n\
         </table>\n\
         <p><a href=\"/dashboard\">Refresh</a></p>\n\
         <form method=\"post\" action=\"/dashboard/logout\">\n\
         <button type=\"submit\">Log out</button>\n\
         </form>"
    );
    page("Dashboard", &body)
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
}
