//! `Host`-header gate. When `ALLOWED_HOST` is set (e.g.
//! `https://backup.my-vehicles.com`), only requests addressed to that
//! host are accepted; direct `http://IP:PORT` access gets 403
//! `{"error":"forbidden"}`. Unset/empty disables the check.
//!
//! Use with `actix_web::middleware::from_fn(allowed_host)`. Reads the
//! expected host from `req.app_data::<web::Data<Config>>()`.
//!
//! The `Host` header is client-controlled: this is defense in depth
//! against casual direct-IP access, NOT authentication — the API key
//! remains the real gate, and TLS enforcement belongs to the reverse
//! proxy (the `Host` header carries no scheme).

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::HOST;
use actix_web::middleware::Next;
use actix_web::{ResponseError, web};

use crate::config::Config;
use crate::error::ApiError;

pub async fn allowed_host(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    // Decide while borrowing `req`; the borrows end before it is consumed.
    let accepted = {
        let expected = req
            .app_data::<web::Data<Config>>()
            .and_then(|cfg| cfg.allowed_host.as_ref());
        match expected {
            None => true,
            Some(expected) => req
                .headers()
                .get(HOST)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|host| expected.matches(host)),
        }
    };

    if !accepted {
        return Ok(req.into_response(ApiError::Forbidden.error_response()));
    }

    next.call(req).await
}

#[cfg(test)]
mod tests {
    use actix_web::{App, HttpResponse, http::StatusCode, middleware::from_fn, test, web};

    use super::*;
    use crate::config::AllowedHost;

    async fn ok_handler() -> HttpResponse {
        HttpResponse::Ok().body("ok")
    }

    fn config(allowed: Option<&str>) -> web::Data<Config> {
        web::Data::new(Config {
            api_key: "secret".into(),
            dashboard_password: String::new(),
            host: "0.0.0.0".into(),
            port: 3000,
            db_path: "test.sqlite".into(),
            allowed_host: allowed.map(|value| AllowedHost::parse(value).unwrap()),
        })
    }

    async fn call(allowed: Option<&str>, host: Option<&str>) -> actix_web::dev::ServiceResponse {
        let app = test::init_service(
            App::new()
                .app_data(config(allowed))
                .wrap(from_fn(allowed_host))
                .route("/", web::get().to(ok_handler)),
        )
        .await;

        let mut req = test::TestRequest::get().uri("/");
        if let Some(host) = host {
            req = req.insert_header((HOST, host));
        }
        test::call_service(&app, req.to_request()).await
    }

    async fn assert_forbidden(res: actix_web::dev::ServiceResponse) {
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let body = test::read_body(res).await;
        assert_eq!(body, web::Bytes::from_static(br#"{"error":"forbidden"}"#));
    }

    const ALLOWED: &str = "https://backup.my-vehicles.com";

    #[actix_web::test]
    async fn unset_allowed_host_accepts_any_host() {
        let res = call(None, Some("192.168.1.50:3000")).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn unset_allowed_host_accepts_missing_host_header() {
        let res = call(None, None).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn accepts_matching_host() {
        let res = call(Some(ALLOWED), Some("backup.my-vehicles.com")).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn accepts_matching_host_case_insensitive() {
        let res = call(Some(ALLOWED), Some("Backup.My-Vehicles.com")).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn accepts_explicit_default_port() {
        let res = call(Some(ALLOWED), Some("backup.my-vehicles.com:443")).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn rejects_direct_ip_host() {
        assert_forbidden(call(Some(ALLOWED), Some("192.168.1.50:3000")).await).await;
    }

    #[actix_web::test]
    async fn rejects_other_domain() {
        assert_forbidden(call(Some(ALLOWED), Some("evil.example.com")).await).await;
    }

    #[actix_web::test]
    async fn rejects_suffix_lookalike_domain() {
        assert_forbidden(call(Some(ALLOWED), Some("backup.my-vehicles.com.evil.com")).await).await;
    }

    #[actix_web::test]
    async fn rejects_wrong_port() {
        assert_forbidden(call(Some(ALLOWED), Some("backup.my-vehicles.com:3000")).await).await;
    }

    #[actix_web::test]
    async fn rejects_missing_host_header() {
        assert_forbidden(call(Some(ALLOWED), None).await).await;
    }

    #[actix_web::test]
    async fn rejects_non_utf8_host_header() {
        let app = test::init_service(
            App::new()
                .app_data(config(Some(ALLOWED)))
                .wrap(from_fn(allowed_host))
                .route("/", web::get().to(ok_handler)),
        )
        .await;
        let req = test::TestRequest::get()
            .uri("/")
            .insert_header((HOST, vec![0xff, 0xfe]))
            .to_request();
        assert_forbidden(test::call_service(&app, req).await).await;
    }

    #[actix_web::test]
    async fn missing_config_disables_the_gate() {
        // No Config in app_data → no allowed host configured → pass through.
        let app = test::init_service(
            App::new()
                .wrap(from_fn(allowed_host))
                .route("/", web::get().to(ok_handler)),
        )
        .await;
        let req = test::TestRequest::get()
            .uri("/")
            .insert_header((HOST, "192.168.1.50:3000"))
            .to_request();
        let res = test::call_service(&app, req).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn custom_port_requires_explicit_port() {
        let allowed = "https://backup.my-vehicles.com:8443";
        let res = call(Some(allowed), Some("backup.my-vehicles.com:8443")).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_forbidden(call(Some(allowed), Some("backup.my-vehicles.com")).await).await;
    }
}
