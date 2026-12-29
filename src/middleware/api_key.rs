//! `x-api-key` gate (Agent C, Phase 1C). FROZEN signature in Phase 0.
//!
//! Use with `actix_web::middleware::from_fn(api_key)`. Reads the expected
//! key from `req.app_data::<web::Data<Config>>()`. Constant-time compare
//! (`subtle`); unset server key rejects everything protected (Go parity).
//! Failure → `ApiError::Unauthorized` (401 `{"error":"unauthorized"}`).

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{ResponseError, web};
use subtle::ConstantTimeEq;

use crate::config::Config;
use crate::error::ApiError;

pub async fn api_key(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    // Decide while borrowing `req`; the borrows end before it is consumed.
    let authorized = {
        let expected = req
            .app_data::<web::Data<Config>>()
            .map(|cfg| cfg.api_key.as_str())
            .unwrap_or("");
        let received = req
            .headers()
            .get("x-api-key")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");

        // An unset server key must reject every request — never fail open
        // (Go parity). `[u8]::ct_eq` short-circuits to false on a length
        // mismatch without comparing content, like Go's ConstantTimeCompare.
        !expected.is_empty() && bool::from(received.as_bytes().ct_eq(expected.as_bytes()))
    };

    if !authorized {
        return Ok(req.into_response(ApiError::Unauthorized.error_response()));
    }

    next.call(req).await
}

#[cfg(test)]
mod tests {
    use actix_web::{App, HttpResponse, http::StatusCode, middleware::from_fn, test, web};

    use super::*;

    async fn ok_handler() -> HttpResponse {
        HttpResponse::Ok().body("ok")
    }

    fn config(key: &str) -> web::Data<Config> {
        web::Data::new(Config {
            api_key: key.to_owned(),
            host: "0.0.0.0".into(),
            port: 3000,
            db_path: "test.sqlite".into(),
            allowed_host: None,
        })
    }

    async fn call(client_key: Option<&str>, server_key: &str) -> actix_web::dev::ServiceResponse {
        let app = test::init_service(
            App::new()
                .app_data(config(server_key))
                .wrap(from_fn(api_key))
                .route("/", web::get().to(ok_handler)),
        )
        .await;

        let mut req = test::TestRequest::get().uri("/");
        if let Some(key) = client_key {
            req = req.insert_header(("x-api-key", key));
        }
        test::call_service(&app, req.to_request()).await
    }

    async fn assert_unauthorized(res: actix_web::dev::ServiceResponse) {
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let body = test::read_body(res).await;
        assert_eq!(
            body,
            web::Bytes::from_static(br#"{"error":"unauthorized"}"#)
        );
    }

    #[actix_web::test]
    async fn api_key_accepts_matching_key() {
        let res = call(Some("secret"), "secret").await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn api_key_rejects_wrong_key() {
        assert_unauthorized(call(Some("wrong"), "secret").await).await;
    }

    #[actix_web::test]
    async fn api_key_rejects_missing_key() {
        assert_unauthorized(call(None, "secret").await).await;
    }

    #[actix_web::test]
    async fn api_key_rejects_empty_client_key() {
        assert_unauthorized(call(Some(""), "secret").await).await;
    }

    #[actix_web::test]
    async fn api_key_rejects_when_server_key_unset_even_if_client_key_matches() {
        // Server key "" and client key "" are byte-equal, but an unset server
        // key must still reject (never fail open).
        assert_unauthorized(call(Some(""), "").await).await;
    }

    #[actix_web::test]
    async fn api_key_rejects_when_server_key_unset_with_any_client_key() {
        assert_unauthorized(call(Some("secret"), "").await).await;
    }

    #[actix_web::test]
    async fn api_key_rejects_when_config_missing() {
        // No Config in app_data → expected key treated as unset → 401.
        let app = test::init_service(
            App::new()
                .wrap(from_fn(api_key))
                .route("/", web::get().to(ok_handler)),
        )
        .await;
        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("x-api-key", "secret"))
            .to_request();
        assert_unauthorized(test::call_service(&app, req).await).await;
    }

    #[actix_web::test]
    async fn api_key_ignores_non_utf8_header_value() {
        // A non-UTF-8 header value cannot match the configured key → 401.
        let app = test::init_service(
            App::new()
                .app_data(config("secret"))
                .wrap(from_fn(api_key))
                .route("/", web::get().to(ok_handler)),
        )
        .await;
        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("x-api-key", vec![0xff, 0xfe]))
            .to_request();
        assert_unauthorized(test::call_service(&app, req).await).await;
    }
}
