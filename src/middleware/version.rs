//! Schema-version gate (Agent C, Phase 1C). FROZEN signature in Phase 0.
//!
//! Use with `actix_web::middleware::from_fn(schema_version)`. Expected
//! value is `config::SCHEMA_VERSION` ("7", hardcoded — never from env).
//!
//! - GET: read `?version=` query param.
//! - POST: peek the body's `version` field ONLY (not the query). Buffer the
//!   payload once, restore it for the handler (`req.set_payload` with the
//!   buffered bytes). Unreadable body → 400 `invalid_body`. Malformed JSON
//!   or non-string `version` → received = "" (the strict decode in the
//!   handler reports malformed bodies later).
//!
//! Mismatch → `ApiError::VersionMismatch { expected, received }` (409).

use actix_web::body::BoxBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{ResponseError, web};

use crate::config::SCHEMA_VERSION;
use crate::error::ApiError;

pub async fn schema_version(
    mut req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    let received = if req.method() == actix_web::http::Method::POST {
        // Buffer the whole payload once, then put it back so the downstream
        // handler still sees the full original body. An unreadable (or
        // over-limit) body is `invalid_body`; a malformed peek is NOT rejected
        // here — it leaves `received` empty and the handler's strict decode
        // reports it later.
        let body = match req.extract::<web::Bytes>().await {
            Ok(body) => body,
            // Return an early response (not `Err`), so the exact 400 body is
            // emitted just like the other gates.
            Err(_) => return Ok(req.into_response(ApiError::InvalidBody.error_response())),
        };
        req.set_payload(body.clone().into());
        peek_version(&body)
    } else {
        // GET (and any non-POST) reads the version from the query only.
        web::Query::<VersionQuery>::from_query(req.query_string())
            .map(|query| query.into_inner().version)
            .unwrap_or_default()
    };

    if received != SCHEMA_VERSION {
        return Ok(req.into_response(
            ApiError::VersionMismatch {
                expected: SCHEMA_VERSION.to_owned(),
                received,
            }
            .error_response(),
        ));
    }

    next.call(req).await
}

/// Query shape for the GET version gate. `#[serde(default)]` makes an absent
/// `version` param deserialize to `""`.
#[derive(serde::Deserialize)]
struct VersionQuery {
    #[serde(default)]
    version: String,
}

/// Peek only the body's `version` field. Malformed JSON, a missing field, or a
/// non-string `version` all yield `""` — the strict decode in the handler is
/// what reports malformed bodies, not this gate.
fn peek_version(body: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("version")
                .and_then(|version| version.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use actix_web::{App, HttpResponse, http::StatusCode, middleware::from_fn, test, web};

    use super::*;
    use crate::config::Config;
    use crate::middleware::api_key::api_key;

    const KEY: &str = "secret";

    async fn echo(body: web::Bytes) -> HttpResponse {
        HttpResponse::Ok().body(body)
    }

    fn config(key: &str) -> web::Data<Config> {
        web::Data::new(Config {
            api_key: key.to_owned(),
            dashboard_password: String::new(),
            host: "0.0.0.0".into(),
            port: 3000,
            db_path: "test.sqlite".into(),
            allowed_host: None,
        })
    }

    /// Build an app with BOTH gates (key checked first — the last `.wrap` runs
    /// first — then version, mirroring the Phase 2 stats/backup scope) and call
    /// it. The dummy handler echoes the body so POST tests can assert the
    /// payload survived the middleware's peek/restore.
    async fn call_gated(
        server_key: &str,
        req: actix_web::test::TestRequest,
    ) -> actix_web::dev::ServiceResponse<BoxBody> {
        let app = test::init_service(
            App::new()
                .app_data(config(server_key))
                .wrap(from_fn(schema_version))
                .wrap(from_fn(api_key))
                .route("/", web::get().to(echo))
                .route("/", web::post().to(echo)),
        )
        .await;
        test::call_service(&app, req.to_request()).await
    }

    fn get(uri: &str, key: Option<&str>) -> actix_web::test::TestRequest {
        let mut req = test::TestRequest::get().uri(uri);
        if let Some(key) = key {
            req = req.insert_header(("x-api-key", key));
        }
        req
    }

    fn post(body: &str, key: Option<&str>) -> actix_web::test::TestRequest {
        let mut req = test::TestRequest::post()
            .uri("/")
            .insert_header(("content-type", "application/json"))
            .set_payload(body.to_owned());
        if let Some(key) = key {
            req = req.insert_header(("x-api-key", key));
        }
        req
    }

    async fn assert_version_mismatch(res: actix_web::dev::ServiceResponse, received: &str) {
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let body = test::read_body(res).await;
        let expected = serde_json::json!({
            "error": "version_mismatch",
            "expected": "7",
            "received": received,
        });
        assert_eq!(body, web::Bytes::from(expected.to_string()));
    }

    async fn assert_unauthorized(res: actix_web::dev::ServiceResponse) {
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let body = test::read_body(res).await;
        assert_eq!(
            body,
            web::Bytes::from_static(br#"{"error":"unauthorized"}"#)
        );
    }

    // ---- GET gate matrix (version from query) ----

    #[actix_web::test]
    async fn get_key_ok_version_ok_passes() {
        let res = call_gated(KEY, get("/?version=7", Some(KEY))).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn get_key_ok_version_bad_is_409() {
        let res = call_gated(KEY, get("/?version=5", Some(KEY))).await;
        assert_version_mismatch(res, "5").await;
    }

    #[actix_web::test]
    async fn get_key_ok_version_missing_is_409_received_empty() {
        let res = call_gated(KEY, get("/", Some(KEY))).await;
        assert_version_mismatch(res, "").await;
    }

    #[actix_web::test]
    async fn get_key_bad_version_ok_is_401() {
        let res = call_gated(KEY, get("/?version=7", Some("wrong"))).await;
        assert_unauthorized(res).await;
    }

    #[actix_web::test]
    async fn get_key_missing_version_ok_is_401() {
        let res = call_gated(KEY, get("/?version=7", None)).await;
        assert_unauthorized(res).await;
    }

    #[actix_web::test]
    async fn get_key_bad_version_bad_is_401_key_checked_first() {
        let res = call_gated(KEY, get("/?version=5", Some("wrong"))).await;
        assert_unauthorized(res).await;
    }

    // ---- POST gate matrix (version from body) ----

    #[actix_web::test]
    async fn post_key_ok_version_ok_passes_and_body_survives_peek() {
        let body = r#"{"version":"7","data":[{"id":"a"}]}"#;
        let res = call_gated(KEY, post(body, Some(KEY))).await;
        assert_eq!(res.status(), StatusCode::OK);
        // The dummy handler echoes the body: assert the FULL original bytes
        // survived the middleware's peek/restore.
        let echoed = test::read_body(res).await;
        assert_eq!(echoed, web::Bytes::from(body));
    }

    #[actix_web::test]
    async fn post_key_ok_version_bad_is_409() {
        let res = call_gated(KEY, post(r#"{"version":"5","data":[]}"#, Some(KEY))).await;
        assert_version_mismatch(res, "5").await;
    }

    #[actix_web::test]
    async fn post_key_ok_version_missing_is_409_received_empty() {
        let res = call_gated(KEY, post(r#"{"data":[]}"#, Some(KEY))).await;
        assert_version_mismatch(res, "").await;
    }

    #[actix_web::test]
    async fn post_key_bad_version_ok_is_401() {
        let res = call_gated(KEY, post(r#"{"version":"7","data":[]}"#, Some("wrong"))).await;
        assert_unauthorized(res).await;
    }

    #[actix_web::test]
    async fn post_key_missing_version_ok_is_401() {
        let res = call_gated(KEY, post(r#"{"version":"7","data":[]}"#, None)).await;
        assert_unauthorized(res).await;
    }

    #[actix_web::test]
    async fn post_ignores_query_version_when_body_version_missing() {
        let req = test::TestRequest::post()
            .uri("/?version=7")
            .insert_header(("x-api-key", KEY))
            .insert_header(("content-type", "application/json"))
            .set_payload(r#"{"data":[]}"#.to_owned());
        let res = call_gated(KEY, req).await;
        assert_version_mismatch(res, "").await;
    }

    #[actix_web::test]
    async fn post_ignores_bad_query_version_when_body_version_ok() {
        let req = test::TestRequest::post()
            .uri("/?version=5")
            .insert_header(("x-api-key", KEY))
            .insert_header(("content-type", "application/json"))
            .set_payload(r#"{"version":"7","data":[]}"#.to_owned());
        let res = call_gated(KEY, req).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    // ---- Unset server key rejects everything ----

    #[actix_web::test]
    async fn unset_server_key_rejects_get_even_with_matching_client_key() {
        let res = call_gated("", get("/?version=7", Some(""))).await;
        assert_unauthorized(res).await;
    }

    #[actix_web::test]
    async fn unset_server_key_rejects_post_even_with_matching_client_key() {
        let res = call_gated("", post(r#"{"version":"7","data":[]}"#, Some(""))).await;
        assert_unauthorized(res).await;
    }

    // ---- Body peek corner cases ----

    #[actix_web::test]
    async fn post_non_string_body_version_is_409_received_empty() {
        let res = call_gated(KEY, post(r#"{"version":6,"data":[]}"#, Some(KEY))).await;
        assert_version_mismatch(res, "").await;
    }

    #[actix_web::test]
    async fn post_malformed_json_body_is_409_received_empty() {
        let res = call_gated(KEY, post(r#"{"version":"#, Some(KEY))).await;
        assert_version_mismatch(res, "").await;
    }

    #[actix_web::test]
    async fn post_oversized_body_is_invalid_body() {
        // A tiny payload limit makes the middleware's buffered read fail,
        // which must surface as 400 invalid_body (not a panic or 409).
        let app = test::init_service(
            App::new()
                .app_data(config(KEY))
                .app_data(web::PayloadConfig::new(8))
                .wrap(from_fn(schema_version))
                .wrap(from_fn(api_key))
                .route("/", web::post().to(echo)),
        )
        .await;
        let res = test::call_service(
            &app,
            post(r#"{"version":"7","data":[]}"#, Some(KEY)).to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = test::read_body(res).await;
        assert_eq!(
            body,
            web::Bytes::from_static(br#"{"error":"invalid_body"}"#)
        );
    }

    // ---- Version-only gate (the /ping wiring: no API key) ----

    #[actix_web::test]
    async fn version_only_get_ok_passes_without_key() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/", web::get().to(echo)),
        )
        .await;
        let res = test::call_service(
            &app,
            test::TestRequest::get().uri("/?version=7").to_request(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn version_only_get_missing_is_409() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(schema_version))
                .route("/", web::get().to(echo)),
        )
        .await;
        let res = test::call_service(&app, test::TestRequest::get().uri("/").to_request()).await;
        assert_version_mismatch(res, "").await;
    }

    // ---- peek_version unit cases ----

    #[actix_web::test]
    async fn peek_version_reads_string_field() {
        assert_eq!(peek_version(br#"{"version":"7"}"#), "7");
    }

    #[actix_web::test]
    async fn peek_version_empty_on_malformed_json() {
        assert_eq!(peek_version(b"{not json"), "");
    }

    #[actix_web::test]
    async fn peek_version_empty_on_missing_field() {
        assert_eq!(peek_version(br#"{"data":[]}"#), "");
    }

    #[actix_web::test]
    async fn peek_version_empty_on_non_string_version() {
        assert_eq!(peek_version(br#"{"version":6}"#), "");
        assert_eq!(peek_version(br#"{"version":null}"#), "");
        assert_eq!(peek_version(br#"{"version":{"a":"7"}}"#), "");
    }
}
