//! Phase 2 contract suite (Gate 2): real HTTP through `actix_web::test`
//! against the production wiring (`configure_app`, same as `main.rs`) and
//! a real temporary SQLite database per test.
//!
//! Sources of truth:
//! - wire contract §1.5/§1.6 (full backup/restore sequences in client
//!   order: vehicles, vehicle_refuels, vehicle_services,
//!   vehicle_service_types, vehicle_service_reminders);
//! - parity corner cases.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use actix_web::body::MessageBody;
use actix_web::dev::ServiceResponse;
use actix_web::http::StatusCode;
use actix_web::middleware::Logger;
use actix_web::{test, web};
use my_vehicles_backup_agent::config::Config;
use my_vehicles_backup_agent::configure_app;
use my_vehicles_backup_agent::store::Store;
use my_vehicles_backup_agent::store::sqlite::SqliteStore;
use serde_json::{Value, json};

/// The test API key (`.env`'s `API_KEY`).
const KEY: &str = "changeme";

/// One fresh SQLite file per test, removed on drop (even on panic).
struct TempDb {
    dir: PathBuf,
    path: String,
}

static DB_COUNTER: AtomicU64 = AtomicU64::new(0);

impl TempDb {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mvba-contract-{}-{}",
            std::process::id(),
            DB_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("database.sqlite").to_string_lossy().into_owned();
        Self { dir, path }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Build the production app over a fresh temp DB. A macro (not a fn) so
/// the opaque `impl Service` type is inferred at each call site.
macro_rules! spawn {
    ($key:expr) => {{
        let db = TempDb::new();
        let store = SqliteStore::connect(&db.path).await.unwrap();
        let store: Arc<dyn Store> = Arc::new(store);
        let config = web::Data::new(Config {
            api_key: $key.to_owned(),
            dashboard_password: String::new(),
            host: "127.0.0.1".into(),
            port: 3000,
            db_path: db.path.clone(),
            allowed_host: None,
        });
        let app = test::init_service(
            configure_app(config, web::Data::new(store)).wrap(Logger::default()),
        )
        .await;
        (db, app)
    }};
}

/// Like `spawn!` but with `ALLOWED_HOST` set, to exercise the host gate.
macro_rules! spawn_with_host {
    ($key:expr, $allowed:expr) => {{
        let db = TempDb::new();
        let store = SqliteStore::connect(&db.path).await.unwrap();
        let store: Arc<dyn Store> = Arc::new(store);
        let config = web::Data::new(Config {
            api_key: $key.to_owned(),
            dashboard_password: String::new(),
            host: "127.0.0.1".into(),
            port: 3000,
            db_path: db.path.clone(),
            allowed_host: Some(
                my_vehicles_backup_agent::config::AllowedHost::parse($allowed).unwrap(),
            ),
        });
        let app = test::init_service(
            configure_app(config, web::Data::new(store)).wrap(Logger::default()),
        )
        .await;
        (db, app)
    }};
}

fn get_req(uri: &str, key: Option<&str>) -> test::TestRequest {
    let mut req = test::TestRequest::get().uri(uri);
    if let Some(key) = key {
        req = req.insert_header(("x-api-key", key));
    }
    req
}

fn post_req(uri: &str, key: Option<&str>, body: &Value) -> test::TestRequest {
    post_raw(uri, key, &body.to_string())
}

fn post_raw(uri: &str, key: Option<&str>, body: &str) -> test::TestRequest {
    let mut req = test::TestRequest::post()
        .uri(uri)
        .insert_header(("content-type", "application/json"))
        .set_payload(body.to_owned());
    if let Some(key) = key {
        req = req.insert_header(("x-api-key", key));
    }
    req
}

fn envelope(rows: Vec<Value>) -> Value {
    json!({ "version": "7", "data": rows })
}

/// POST a table and assert 201; returns the counts body.
macro_rules! post_ok {
    ($app:expr, $path:expr, $rows:expr) => {{
        let res = test::call_service(
            &$app,
            post_req($path, Some(KEY), &envelope($rows)).to_request(),
        )
        .await;
        expect_json(res, StatusCode::CREATED).await
    }};
}

async fn expect_json<B: MessageBody>(res: ServiceResponse<B>, status: StatusCode) -> Value {
    assert_eq!(res.status(), status);
    test::read_body_json(res).await
}

async fn expect_error<B: MessageBody>(res: ServiceResponse<B>, status: StatusCode, message: &str) {
    let body = expect_json(res, status).await;
    assert_eq!(body, json!({ "error": message }));
}

/// GET rows are unordered; compare by id.
fn by_id(rows: &[Value]) -> Vec<Value> {
    let mut rows = rows.to_vec();
    rows.sort_by_key(|row| row["id"].as_str().unwrap().to_owned());
    rows
}

// Row builders. Optional fields are explicit `null` so POSTed rows compare
// equal to GET output (models serialize nulls, never omit them).

fn vehicle(id: &str, plate: &str) -> Value {
    json!({
        "id": id,
        "plate_number": plate,
        "brand": "Fiat",
        "model": "Panda",
        "year": 2020,
        "fuel_type": "PETROL",
        "fuel_unit": "LITERS",
        "purchase_date": null,
        "purchase_odometer": null,
        "color": "#4CAF50"
    })
}

fn refuel(id: &str, vehicle_id: &str) -> Value {
    json!({
        "id": id,
        "vehicle_id": vehicle_id,
        "date": 19_000,
        "unit_price": 1.85,
        "liters": 40.0,
        "total_price": 74.0,
        "tank_status": 80,
        "place": "Shell",
        "odometer": 15_000
    })
}

fn service_type(id: &str, label: &str) -> Value {
    json!({ "id": id, "icon": "wrench", "label": label })
}

fn service(id: &str, vehicle_id: &str, type_id: &str) -> Value {
    json!({
        "id": id,
        "vehicle_id": vehicle_id,
        "vehicle_service_type_id": type_id,
        "date": 19_100,
        "amount": 120.5,
        "place": null,
        "notes": "annual check",
        "odometer": null
    })
}

fn reminder(id: &str, vehicle_id: &str, type_id: &str) -> Value {
    json!({
        "id": id,
        "vehicle_id": vehicle_id,
        "vehicle_service_type_id": type_id,
        "every": 15000,
        "interval_value": 1,
        "interval_unit": "YEARS",
        "created_at": 20816
    })
}

// ---- Core backup/restore contract tests ----

#[actix_web::test]
async fn post_then_get_round_trip() {
    let (_db, app) = spawn!(KEY);
    let rows = vec![vehicle("v1", "AA111AA"), vehicle("v2", "BB222BB")];

    let body = post_ok!(app, "/backup/vehicles", rows.clone());
    assert_eq!(body, json!({ "upserted_count": 2, "deleted_count": 0 }));

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["version"], "7");
    assert_eq!(by_id(body["data"].as_array().unwrap()), by_id(&rows));
}

#[actix_web::test]
async fn second_post_drops_missing_records() {
    let (_db, app) = spawn!(KEY);
    post_ok!(
        app,
        "/backup/vehicles",
        vec![
            vehicle("v1", "AA111AA"),
            vehicle("v2", "BB222BB"),
            vehicle("v3", "CC333CC")
        ]
    );

    // v3 is dropped, v4 is new: v1/v2 survive, v3 deleted, v4 inserted.
    let body = post_ok!(
        app,
        "/backup/vehicles",
        vec![
            vehicle("v1", "AA111AA"),
            vehicle("v2", "BB222BB"),
            vehicle("v4", "DD444DD")
        ]
    );
    assert_eq!(body, json!({ "upserted_count": 3, "deleted_count": 1 }));

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    let ids: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&"v1") && ids.contains(&"v2") && ids.contains(&"v4"));
}

#[actix_web::test]
async fn empty_post_wipes_table() {
    let (_db, app) = spawn!(KEY);
    post_ok!(app, "/backup/vehicles", vec![vehicle("v1", "AA111AA")]);

    let body = post_ok!(app, "/backup/vehicles", vec![]);
    assert_eq!(body, json!({ "upserted_count": 0, "deleted_count": 1 }));

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"], json!([]));
}

#[actix_web::test]
async fn duplicate_id_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            Some(KEY),
            &envelope(vec![vehicle("v1", "AA111AA"), vehicle("v1", "BB222BB")]),
        )
        .to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "duplicate id \"v1\" in payload",
    )
    .await;
}

#[actix_web::test]
async fn unknown_row_field_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    // Unknown key: the correct one is plate_number.
    row["plateNumber"] = json!("camelCaseGhost");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: unknown field \"plateNumber\"",
    )
    .await;
}

#[actix_web::test]
async fn missing_required_field_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    row.as_object_mut().unwrap().remove("color");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"color\" is required",
    )
    .await;
}

#[actix_web::test]
async fn invalid_enum_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    row["fuel_type"] = json!("ELECTRIC");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"fuel_type\" must be one of [PETROL DIESEL]",
    )
    .await;
}

#[actix_web::test]
async fn version_mismatch_is_rejected_and_does_not_write() {
    let (_db, app) = spawn!(KEY);
    let mut body = envelope(vec![vehicle("v1", "AA111AA")]);
    body["version"] = json!("5");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &body).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "5" })
    );

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"], json!([]));
}

#[actix_web::test]
async fn missing_api_key_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            None,
            &envelope(vec![vehicle("v1", "AA111AA")]),
        )
        .to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;
}

#[actix_web::test]
async fn wrong_api_key_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            Some("wrong-key"),
            &envelope(vec![vehicle("v1", "AA111AA")]),
        )
        .to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;
}

#[actix_web::test]
async fn healthcheck_is_public_and_unversioned() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(&app, get_req("/healthcheck", None).to_request()).await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body, json!({ "status": "ok" }));
}

#[actix_web::test]
async fn ping_is_public_and_version_gated() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(&app, get_req("/ping?version=7", None).to_request()).await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["schema_version"], "7");
    // UTC ISO-8601 with millisecond precision and literal Z.
    let timestamp = body["timestamp"].as_str().unwrap();
    assert_eq!(timestamp.len(), 24, "unexpected timestamp: {timestamp}");
    assert!(timestamp.ends_with('Z'));

    let res = test::call_service(&app, get_req("/ping?version=5", None).to_request()).await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "5" })
    );
}

#[actix_web::test]
async fn dashboard_stats() {
    let (_db, app) = spawn!(KEY);
    post_ok!(
        app,
        "/backup/vehicles",
        vec![vehicle("v1", "AA111AA"), vehicle("v2", "BB222BB")]
    );

    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(
        body,
        json!({
            "data": {
                "vehicles": 2,
                "refuels": 0,
                "services": 0,
                "service_types": 0,
                "service_reminders": 0
            }
        })
    );
}

// ---- Wire contract §1.5: full backup sequence in client order ----

#[actix_web::test]
async fn full_backup_sequence_in_client_order() {
    let (_db, app) = spawn!(KEY);

    // Step PING (the ViewModel pings before uploading).
    let res = test::call_service(&app, get_req("/ping?version=7", Some(KEY)).to_request()).await;
    expect_json(res, StatusCode::OK).await;

    let vehicles = vec![vehicle("v1", "AA111AA"), vehicle("v2", "BB222BB")];
    let refuels = vec![refuel("r1", "v1"), refuel("r2", "v1"), refuel("r3", "v2")];
    let services = vec![service("s1", "v1", "st1"), service("s2", "v2", "st2")];
    let types = vec![
        service_type("st1", "Oil change"),
        service_type("st2", "Tyres"),
    ];
    let reminders = vec![reminder("rem1", "v1", "st1")];

    // Client order: vehicles, refuels, SERVICES, TYPES, reminders.
    let mut total = 0;
    for (path, rows) in [
        ("/backup/vehicles", vehicles),
        ("/backup/vehicle_refuels", refuels),
        ("/backup/vehicle_services", services),
        ("/backup/vehicle_service_types", types),
        ("/backup/vehicle_service_reminders", reminders),
    ] {
        let body = post_ok!(app, path, rows);
        total += body["upserted_count"].as_u64().unwrap();
    }
    assert_eq!(total, 10);

    // After success the VM reloads dashboard stats.
    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(
        body,
        json!({
            "data": {
                "vehicles": 2,
                "refuels": 3,
                "services": 2,
                "service_types": 2,
                "service_reminders": 1
            }
        })
    );
}

// ---- Wire contract §1.6: restore sequence in client order ----

#[actix_web::test]
async fn restore_sequence_in_client_order_round_trips_all_tables() {
    let (_db, app) = spawn!(KEY);

    let vehicles = vec![vehicle("v1", "AA111AA"), vehicle("v2", "BB222BB")];
    let refuels = vec![refuel("r1", "v1"), refuel("r2", "v2")];
    let services = vec![service("s1", "v1", "st1")];
    let types = vec![
        service_type("st1", "Oil change"),
        service_type("st2", "Tyres"),
    ];
    let reminders = vec![reminder("rem1", "v1", "st1"), reminder("rem2", "v2", "st2")];

    post_ok!(app, "/backup/vehicles", vehicles.clone());
    post_ok!(app, "/backup/vehicle_refuels", refuels.clone());
    post_ok!(app, "/backup/vehicle_services", services.clone());
    post_ok!(app, "/backup/vehicle_service_types", types.clone());
    post_ok!(app, "/backup/vehicle_service_reminders", reminders.clone());

    // Download ALL five tables first, in the client's order; every row
    // round-trips exactly (epoch-day ints, floats, nulls included).
    let mut imported = 0;
    for (path, posted) in [
        ("/backup/vehicles", vehicles),
        ("/backup/vehicle_refuels", refuels),
        ("/backup/vehicle_services", services),
        ("/backup/vehicle_service_types", types),
        ("/backup/vehicle_service_reminders", reminders),
    ] {
        let res = test::call_service(
            &app,
            get_req(&format!("{path}?version=7"), Some(KEY)).to_request(),
        )
        .await;
        let body = expect_json(res, StatusCode::OK).await;
        assert_eq!(body["version"], "7");
        let data = body["data"].as_array().unwrap();
        assert_eq!(by_id(data), by_id(&posted), "round-trip failed for {path}");
        imported += data.len();
    }
    assert_eq!(imported, 9);
}

// ---- Parity corner cases ----

#[actix_web::test]
async fn omitted_optional_fields_serialize_as_null_on_get() {
    let (_db, app) = spawn!(KEY);
    // Client omits null fields (Gson default); GET must still emit them.
    let row = json!({
        "id": "v1",
        "plate_number": "AA111AA",
        "brand": "Fiat",
        "model": "Panda",
        "year": 2020,
        "fuel_type": "PETROL",
        "fuel_unit": "LITERS",
        "color": "#4CAF50"
    });
    post_ok!(app, "/backup/vehicles", vec![row]);

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"], json!([vehicle("v1", "AA111AA")]));
}

#[actix_web::test]
async fn explicit_null_optional_fields_round_trip() {
    let (_db, app) = spawn!(KEY);
    let mut row = refuel("r1", "v1");
    row["tank_status"] = json!(null);
    row["place"] = json!(null);
    row["odometer"] = json!(null);
    post_ok!(app, "/backup/vehicle_refuels", vec![row.clone()]);

    let res = test::call_service(
        &app,
        get_req("/backup/vehicle_refuels?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"], json!([row]));
}

#[actix_web::test]
async fn null_data_wipes_table() {
    let (_db, app) = spawn!(KEY);
    post_ok!(app, "/backup/vehicles", vec![vehicle("v1", "AA111AA")]);

    // A null `data` decodes to an empty list: wipe, not 400.
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            Some(KEY),
            &json!({ "version": "7", "data": null }),
        )
        .to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CREATED).await;
    assert_eq!(body, json!({ "upserted_count": 0, "deleted_count": 1 }));
}

#[actix_web::test]
async fn omitted_data_wipes_table() {
    let (_db, app) = spawn!(KEY);
    post_ok!(app, "/backup/vehicles", vec![vehicle("v1", "AA111AA")]);

    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &json!({ "version": "7" })).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CREATED).await;
    assert_eq!(body, json!({ "upserted_count": 0, "deleted_count": 1 }));
}

#[actix_web::test]
async fn unknown_top_level_key_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut body = envelope(vec![vehicle("v1", "AA111AA")]);
    body["extra"] = json!(1);
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &body).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::BAD_REQUEST).await;
    let message = body["error"].as_str().unwrap();
    assert!(
        message.starts_with("invalid request body: ") && message.contains("extra"),
        "unexpected message: {message}"
    );
}

#[actix_web::test]
async fn null_required_field_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    row["color"] = json!(null);
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"color\" is required",
    )
    .await;
}

#[actix_web::test]
async fn json_type_mismatch_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    row["year"] = json!("2020"); // string where an int is required
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::BAD_REQUEST).await;
    let message = body["error"].as_str().unwrap();
    assert!(
        message.starts_with("invalid request body: "),
        "unexpected message: {message}"
    );
}

#[actix_web::test]
async fn malformed_json_body_is_409_received_empty() {
    let (_db, app) = spawn!(KEY);
    // The version middleware peeks first: unparseable body → received ""
    // → 409 (not 400). Frozen parity corner.
    let res = test::call_service(
        &app,
        post_raw("/backup/vehicles", Some(KEY), "{not json").to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "" })
    );
}

#[actix_web::test]
async fn non_string_body_version_is_409_received_empty() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            Some(KEY),
            &json!({ "version": 6, "data": [] }),
        )
        .to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "" })
    );
}

#[actix_web::test]
async fn post_version_comes_from_body_not_query() {
    let (_db, app) = spawn!(KEY);
    // Bad query version is ignored when the body's version is correct.
    let body = post_ok!(
        app,
        "/backup/vehicles?version=5",
        vec![vehicle("v1", "AA111AA")]
    );
    assert_eq!(body["upserted_count"], 1);

    // Good query version does not rescue a body without version.
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles?version=7",
            Some(KEY),
            &json!({ "data": [] }),
        )
        .to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "" })
    );
}

#[actix_web::test]
async fn get_missing_version_is_409_received_empty() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(&app, get_req("/backup/vehicles", Some(KEY)).to_request()).await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "" })
    );
}

#[actix_web::test]
async fn unset_server_key_rejects_protected_routes() {
    let (_db, app) = spawn!("");
    // Never fail open: even a matching (empty) client key is rejected.
    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", Some("")).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;

    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(""), &envelope(vec![])).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some("")).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;

    // Exempt routes stay public.
    let res = test::call_service(&app, get_req("/ping?version=7", None).to_request()).await;
    expect_json(res, StatusCode::OK).await;
    let res = test::call_service(&app, get_req("/healthcheck", None).to_request()).await;
    expect_json(res, StatusCode::OK).await;
}

#[actix_web::test]
async fn ping_ignores_api_key_header() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        get_req("/ping?version=7", Some("wrong-key")).to_request(),
    )
    .await;
    expect_json(res, StatusCode::OK).await;
}

#[actix_web::test]
async fn stats_gates_key_and_version() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", None).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;

    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=5", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "5" })
    );

    let res = test::call_service(&app, get_req("/dashboard/stats", Some(KEY)).to_request()).await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "" })
    );
}

#[actix_web::test]
async fn get_backup_requires_api_key() {
    let (_db, app) = spawn!(KEY);
    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", None).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some("wrong-key")).to_request(),
    )
    .await;
    expect_error(res, StatusCode::UNAUTHORIZED, "unauthorized").await;
}

#[actix_web::test]
async fn backup_is_fail_fast_without_cross_table_rollback() {
    let (_db, app) = spawn!(KEY);
    post_ok!(app, "/backup/vehicles", vec![vehicle("v1", "AA111AA")]);

    // Second table fails the version gate: first error aborts the client
    // sequence, but the earlier table stays replaced (no cross-table tx).
    let mut body = envelope(vec![refuel("r1", "v1")]);
    body["version"] = json!("5");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicle_refuels", Some(KEY), &body).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "5" })
    );

    let res = test::call_service(
        &app,
        get_req("/backup/vehicles?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"], json!([vehicle("v1", "AA111AA")]));
}

#[actix_web::test]
async fn unknown_table_is_404() {
    let (_db, app) = spawn!(KEY);
    // `attachments` is out of scope for v1: no route exists.
    let res = test::call_service(
        &app,
        get_req("/backup/attachments?version=7", Some(KEY)).to_request(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let res = test::call_service(
        &app,
        post_req("/backup/attachments", Some(KEY), &envelope(vec![])).to_request(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[actix_web::test]
async fn invalid_fuel_unit_enum_message() {
    let (_db, app) = spawn!(KEY);
    let mut row = vehicle("v1", "AA111AA");
    row["fuel_unit"] = json!("GALLONS");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &envelope(vec![row])).to_request(),
    )
    .await;
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"fuel_unit\" must be one of [LITERS]",
    )
    .await;
}

#[actix_web::test]
async fn duplicate_empty_id_is_not_400() {
    let (_db, app) = spawn!(KEY);
    // Duplicate EMPTY ids skip the 400 check and fail at the DB layer
    // (PK violation) → 500, not 400.
    let res = test::call_service(
        &app,
        post_req(
            "/backup/vehicles",
            Some(KEY),
            &envelope(vec![vehicle("", "AA111AA"), vehicle("", "BB222BB")]),
        )
        .to_request(),
    )
    .await;
    expect_error(res, StatusCode::INTERNAL_SERVER_ERROR, "internal_error").await;
}

#[actix_web::test]
async fn payload_over_default_256kb_is_accepted() {
    let (_db, app) = spawn!(KEY);
    // No body size limit: actix's 256 KB default must not reject real
    // backups. Also exercises chunked inserts (>200 rows).
    let rows: Vec<Value> = (0..2000)
        .map(|i| vehicle(&format!("v{i:04}"), &format!("AA{i:05}BB")))
        .collect();
    let body = envelope(rows);
    assert!(body.to_string().len() > 256 * 1024);

    let res = test::call_service(
        &app,
        post_req("/backup/vehicles", Some(KEY), &body).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CREATED).await;
    assert_eq!(body, json!({ "upserted_count": 2000, "deleted_count": 0 }));

    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(body["data"]["vehicles"], 2000);
}

#[actix_web::test]
async fn stats_after_wipe_returns_zeros() {
    let (_db, app) = spawn!(KEY);
    post_ok!(app, "/backup/vehicles", vec![vehicle("v1", "AA111AA")]);
    post_ok!(app, "/backup/vehicles", vec![]);

    let res = test::call_service(
        &app,
        get_req("/dashboard/stats?version=7", Some(KEY)).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::OK).await;
    assert_eq!(
        body,
        json!({
            "data": {
                "vehicles": 0,
                "refuels": 0,
                "services": 0,
                "service_types": 0,
                "service_reminders": 0
            }
        })
    );
}

// ---- ALLOWED_HOST gate (Host header) ----

const ALLOWED: &str = "https://backup.my-vehicles.com";
const ALLOWED_HOST_HEADER: &str = "backup.my-vehicles.com";
const IP_HOST_HEADER: &str = "192.168.1.50:3000";

#[actix_web::test]
async fn host_gate_accepts_matching_host_on_backup() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    let req = post_req(
        "/backup/vehicles",
        Some(KEY),
        &envelope(vec![vehicle("v1", "AA111AA")]),
    )
    .insert_header(("Host", ALLOWED_HOST_HEADER))
    .to_request();
    let res = test::call_service(&app, req).await;
    let body = expect_json(res, StatusCode::CREATED).await;
    assert_eq!(body, json!({ "upserted_count": 1, "deleted_count": 0 }));
}

#[actix_web::test]
async fn host_gate_rejects_direct_ip_on_backup() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    let req = post_req(
        "/backup/vehicles",
        Some(KEY),
        &envelope(vec![vehicle("v1", "AA111AA")]),
    )
    .insert_header(("Host", IP_HOST_HEADER))
    .to_request();
    let res = test::call_service(&app, req).await;
    expect_error(res, StatusCode::FORBIDDEN, "forbidden").await;
}

#[actix_web::test]
async fn host_gate_runs_before_api_key() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    // Wrong host AND wrong key: the host gate must answer 403, not 401.
    let req = post_req("/backup/vehicles", Some("wrong"), &envelope(vec![]))
        .insert_header(("Host", IP_HOST_HEADER))
        .to_request();
    let res = test::call_service(&app, req).await;
    expect_error(res, StatusCode::FORBIDDEN, "forbidden").await;
}

#[actix_web::test]
async fn host_gate_rejects_missing_host_header() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    let req = get_req("/dashboard/stats?version=7", Some(KEY)).to_request();
    let res = test::call_service(&app, req).await;
    expect_error(res, StatusCode::FORBIDDEN, "forbidden").await;
}

#[actix_web::test]
async fn host_gate_accepts_matching_host_on_stats() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    let req = get_req("/dashboard/stats?version=7", Some(KEY))
        .insert_header(("Host", ALLOWED_HOST_HEADER))
        .to_request();
    let res = test::call_service(&app, req).await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[actix_web::test]
async fn host_gate_leaves_healthcheck_open_for_ip() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    // Docker's healthcheck hits /healthcheck via localhost — never gated.
    let req = get_req("/healthcheck", None)
        .insert_header(("Host", IP_HOST_HEADER))
        .to_request();
    let res = test::call_service(&app, req).await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[actix_web::test]
async fn host_gate_gates_ping() {
    let (_db, app) = spawn_with_host!(KEY, ALLOWED);
    let ok = get_req("/ping?version=7", None)
        .insert_header(("Host", ALLOWED_HOST_HEADER))
        .to_request();
    assert_eq!(test::call_service(&app, ok).await.status(), StatusCode::OK);

    let ip = get_req("/ping?version=7", None)
        .insert_header(("Host", IP_HOST_HEADER))
        .to_request();
    let res = test::call_service(&app, ip).await;
    expect_error(res, StatusCode::FORBIDDEN, "forbidden").await;
}

#[actix_web::test]
async fn host_gate_disabled_when_unset_accepts_ip() {
    let (_db, app) = spawn!(KEY);
    let req = post_req(
        "/backup/vehicles",
        Some(KEY),
        &envelope(vec![vehicle("v1", "AA111AA")]),
    )
    .insert_header(("Host", IP_HOST_HEADER))
    .to_request();
    let res = test::call_service(&app, req).await;
    assert_eq!(res.status(), StatusCode::CREATED);
}

// ---- Reminder cadence (schema v7) ----

/// POST one reminder row and return the response.
macro_rules! post_reminder {
    ($app:expr, $row:expr) => {
        test::call_service(
            &$app,
            post_req(
                "/backup/vehicle_service_reminders",
                Some(KEY),
                &envelope(vec![$row]),
            )
            .to_request(),
        )
        .await
    };
}

/// GET the reminders table and return its `data` array.
macro_rules! get_reminders {
    ($app:expr) => {{
        let res = test::call_service(
            &$app,
            get_req("/backup/vehicle_service_reminders?version=7", Some(KEY)).to_request(),
        )
        .await;
        expect_json(res, StatusCode::OK).await["data"].clone()
    }};
}

#[actix_web::test]
async fn reminder_with_km_cadence_only_round_trips_with_null_interval() {
    let (_db, app) = spawn!(KEY);
    let row = json!({
        "id": "rem1",
        "vehicle_id": "v1",
        "vehicle_service_type_id": "st1",
        "every": 15000
    });
    post_ok!(app, "/backup/vehicle_service_reminders", vec![row]);

    assert_eq!(
        get_reminders!(app),
        json!([{
            "id": "rem1",
            "vehicle_id": "v1",
            "vehicle_service_type_id": "st1",
            "every": 15000,
            "interval_value": null,
            "interval_unit": null,
            "created_at": null
        }])
    );
}

#[actix_web::test]
async fn reminder_with_time_cadence_only_round_trips_with_null_every() {
    let (_db, app) = spawn!(KEY);
    let row = json!({
        "id": "rem1",
        "vehicle_id": "v1",
        "vehicle_service_type_id": "st1",
        "every": null,
        "interval_value": 2,
        "interval_unit": "YEARS",
        "created_at": 20816
    });
    post_ok!(app, "/backup/vehicle_service_reminders", vec![row.clone()]);

    assert_eq!(get_reminders!(app), json!([row]));
}

#[actix_web::test]
async fn reminder_with_both_cadences_round_trips() {
    let (_db, app) = spawn!(KEY);
    let row = reminder("rem1", "v1", "st1");
    post_ok!(app, "/backup/vehicle_service_reminders", vec![row.clone()]);

    assert_eq!(get_reminders!(app), json!([row]));
}

#[actix_web::test]
async fn reminder_every_interval_unit_is_accepted() {
    let (_db, app) = spawn!(KEY);
    let rows: Vec<Value> = ["DAYS", "MONTHS", "YEARS"]
        .iter()
        .map(|unit| {
            let mut row = reminder(&format!("rem-{unit}"), "v1", "st1");
            row["interval_unit"] = json!(unit);
            row
        })
        .collect();
    post_ok!(app, "/backup/vehicle_service_reminders", rows.clone());

    let data = get_reminders!(app);
    assert_eq!(by_id(data.as_array().unwrap()), by_id(&rows));
}

#[actix_web::test]
async fn reminder_invalid_interval_unit_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = reminder("rem1", "v1", "st1");
    row["interval_unit"] = json!("WEEKS");
    let res = post_reminder!(app, row);
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"interval_unit\" must be one of [DAYS MONTHS YEARS]",
    )
    .await;
}

#[actix_web::test]
async fn reminder_half_set_interval_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut row = reminder("rem1", "v1", "st1");
    row.as_object_mut().unwrap().remove("interval_unit");
    let res = post_reminder!(app, row);
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"interval_value\" and \"interval_unit\" must be both set or both null",
    )
    .await;
}

#[actix_web::test]
async fn reminder_without_any_cadence_is_rejected_and_does_not_write() {
    let (_db, app) = spawn!(KEY);
    post_ok!(
        app,
        "/backup/vehicle_service_reminders",
        vec![reminder("keep", "v1", "st1")]
    );
    let row = json!({
        "id": "rem1",
        "vehicle_id": "v1",
        "vehicle_service_type_id": "st1",
        "every": null,
        "interval_value": null,
        "interval_unit": null,
        "created_at": 20816
    });
    let res = post_reminder!(app, row);
    expect_error(
        res,
        StatusCode::BAD_REQUEST,
        "data[0]: \"every\" or \"interval_value\"/\"interval_unit\" is required",
    )
    .await;

    assert_eq!(get_reminders!(app), json!([reminder("keep", "v1", "st1")]));
}

#[actix_web::test]
async fn schema_version_6_is_rejected() {
    let (_db, app) = spawn!(KEY);
    let mut body = envelope(vec![reminder("rem1", "v1", "st1")]);
    body["version"] = json!("6");
    let res = test::call_service(
        &app,
        post_req("/backup/vehicle_service_reminders", Some(KEY), &body).to_request(),
    )
    .await;
    let body = expect_json(res, StatusCode::CONFLICT).await;
    assert_eq!(
        body,
        json!({ "error": "version_mismatch", "expected": "7", "received": "6" })
    );
}
