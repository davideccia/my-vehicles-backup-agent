//! `/healthcheck` (no gates) and `/ping` (version gate, no API key).
//! Agent C owns this file in Phase 1C.

use actix_web::{HttpResponse, get};
use serde_json::json;

use crate::config::SCHEMA_VERSION;
use crate::error::ApiError;

/// Liveness probe: 200 `{"status":"ok"}` — no API key, no version gate
/// (Go `health_controller.go`; used by the Docker HEALTHCHECK).
#[get("/healthcheck")]
pub async fn healthcheck() -> HttpResponse {
    HttpResponse::Ok().json(json!({ "status": "ok" }))
}

/// 200 `{"status":"ok","schema_version":"6","timestamp":"<UTC ISO ms>"}`.
/// Timestamp format: `2026-12-27T10:00:00.000Z` (chrono, UTC, millisecond
/// precision, literal `Z`). Version gate runs in middleware.
///
/// Plain handler (no route macro): `configure_app` registers it on a
/// `web::resource("/ping")` so the version gate can wrap that resource only.
pub async fn ping() -> Result<HttpResponse, ApiError> {
    // UTC, ISO-8601, millisecond precision, literal `Z` — matches the Go
    // `time.Now().UTC().Format("2006-01-02T15:04:05.000Z")` and the NestJS
    // reference's `new Date().toISOString()`.
    let timestamp = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    Ok(HttpResponse::Ok().json(json!({
        "status": "ok",
        "schema_version": SCHEMA_VERSION,
        "timestamp": timestamp,
    })))
}

#[cfg(test)]
mod tests {
    use actix_web::{App, http::StatusCode, middleware::from_fn, test, web};

    use super::*;
    use crate::middleware::version::schema_version;

    #[actix_web::test]
    async fn healthcheck_returns_ok_with_no_gates() {
        // No API key, no version gate — registered bare.
        let app = test::init_service(App::new().service(healthcheck)).await;
        let res = test::call_service(
            &app,
            test::TestRequest::get().uri("/healthcheck").to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
        let body = test::read_body(res).await;
        assert_eq!(body, web::Bytes::from_static(br#"{"status":"ok"}"#));
    }

    #[actix_web::test]
    async fn ping_timestamp_matches_iso_millisecond_utc_format() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/ping", web::get().to(ping)),
        )
        .await;
        let res = test::call_service(
            &app,
            test::TestRequest::get().uri("/ping?version=6").to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);

        let body = test::read_body(res).await;
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["status"], "ok");
        assert_eq!(value["schema_version"], "6");

        let timestamp = value["timestamp"].as_str().unwrap();
        // Equivalent to ^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$
        // (e.g. 2026-12-27T10:00:00.000Z), checked by position without a
        // regex dependency.
        let ts = timestamp.as_bytes();
        assert_eq!(ts.len(), 24, "unexpected timestamp length: {timestamp}");
        for (i, sep) in [
            (4, b'-'),
            (7, b'-'),
            (10, b'T'),
            (13, b':'),
            (16, b':'),
            (19, b'.'),
            (23, b'Z'),
        ] {
            assert_eq!(ts[i], sep, "bad separator at {i} in {timestamp}");
        }
        for i in [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18, 20, 21, 22] {
            assert!(ts[i].is_ascii_digit(), "non-digit at {i} in {timestamp}");
        }
    }

    #[actix_web::test]
    async fn ping_version_mismatch_is_409() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/ping", web::get().to(ping)),
        )
        .await;
        let res = test::call_service(
            &app,
            test::TestRequest::get().uri("/ping?version=5").to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::CONFLICT);
    }

    #[actix_web::test]
    async fn ping_missing_version_is_409() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/ping", web::get().to(ping)),
        )
        .await;
        let res =
            test::call_service(&app, test::TestRequest::get().uri("/ping").to_request()).await;
        assert_eq!(res.status(), StatusCode::CONFLICT);
    }

    #[actix_web::test]
    async fn ping_ignores_api_key_header() {
        // /ping has no key gate: a wrong key must not cause 401.
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/ping", web::get().to(ping)),
        )
        .await;
        let res = test::call_service(
            &app,
            test::TestRequest::get()
                .uri("/ping?version=6")
                .insert_header(("x-api-key", "wrong"))
                .to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
    }
}
