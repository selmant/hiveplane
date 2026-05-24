use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
pub use hiveplane_api as api;
pub use hiveplane_api::{
    Config,
    app::build_app,
    auth::{cluster, session},
    db::postgres,
    state::AppState,
};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tower::ServiceExt;

#[allow(dead_code)]
mod support;

fn docker_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn build_test_config(database_url: String) -> Config {
    Config {
        bind_addr: "127.0.0.1:0".parse().expect("test bind addr should parse"),
        database_url,
        session_cookie_name: "hiveplane_session".to_string(),
        session_cookie_secure: false,
        session_signing_secret:
            "dev-session-signing-secret-change-me-before-production-rotate-immediately".to_string(),
        session_inactivity_timeout_secs: 1800,
        session_max_age_secs: 604800,
        public_api_base_url: "https://api.example.test".to_string(),
        bootstrap_chart_path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../deploy/helm/hiveplane"),
        heartbeat_grace_secs: 90,
        billing: None,
    }
}

async fn build_test_app(database_url: String) -> Router {
    let config = build_test_config(database_url);
    let db = postgres::connect_and_migrate(&config.database_url)
        .await
        .expect("test database should migrate");
    hiveplane_api::auth::session::migrate_session_store(db.agent())
        .await
        .expect("session store should migrate");
    build_app(Arc::new(AppState::with_db(config, db))).expect("test app must build")
}

async fn request_json(
    app: &Router,
    method: Method,
    uri: &str,
    payload: Value,
    cookie: Option<&str>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");

    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }

    let request = builder
        .body(Body::from(payload.to_string()))
        .expect("json request should build");

    app.clone()
        .oneshot(request)
        .await
        .expect("route should respond")
}

async fn request_empty(
    app: &Router,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
) -> axum::response::Response {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }

    let request = builder
        .body(Body::empty())
        .expect("empty request should build");

    app.clone()
        .oneshot(request)
        .await
        .expect("route should respond")
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body should be readable");
    serde_json::from_slice(&bytes).expect("body should be valid json")
}

fn session_cookie(response: &axum::response::Response) -> String {
    response
        .headers()
        .get(header::SET_COOKIE)
        .expect("set-cookie should be present")
        .to_str()
        .expect("set-cookie should be utf8")
        .split(';')
        .next()
        .expect("cookie pair should be present")
        .to_string()
}

#[tokio::test]
async fn session_cookie_restores_owner_context() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let create_response = request_json(
        &app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": "Refresh Test Company",
            "slug": "refresh-test",
            "email": "owner@refresh.test",
            "password": "CorrectPassword1!"
        }),
        None,
    )
    .await;
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let create_cookie = session_cookie(&create_response);
    let create_body = json_body(create_response).await;
    let company_id = create_body["company_id"]
        .as_str()
        .expect("company id should be string")
        .to_string();

    let logout_response = request_empty(
        &app,
        Method::DELETE,
        "/v1/sessions/current",
        Some(&create_cookie),
    )
    .await;
    assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

    let login_response = request_json(
        &app,
        Method::POST,
        "/v1/sessions",
        json!({
            "email": "OWNER@REFRESH.TEST",
            "password": "CorrectPassword1!"
        }),
        None,
    )
    .await;
    assert_eq!(login_response.status(), StatusCode::OK);
    let login_cookie = session_cookie(&login_response);

    let current_company_response = request_empty(
        &app,
        Method::GET,
        "/v1/companies/current",
        Some(&login_cookie),
    )
    .await;
    assert_eq!(current_company_response.status(), StatusCode::OK);
    let current_company_body = json_body(current_company_response).await;
    assert_eq!(current_company_body["id"], json!(company_id));

    let by_id_response = request_empty(
        &app,
        Method::GET,
        &format!("/v1/companies/{company_id}"),
        Some(&login_cookie),
    )
    .await;
    assert_eq!(by_id_response.status(), StatusCode::OK);
}

#[tokio::test]
async fn logout_invalidates_session_cookie() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let create_response = request_json(
        &app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": "Logout Test Company",
            "slug": "logout-test",
            "email": "owner@logout.test",
            "password": "CorrectPassword1!"
        }),
        None,
    )
    .await;
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let cookie = session_cookie(&create_response);

    let current_before_logout =
        request_empty(&app, Method::GET, "/v1/companies/current", Some(&cookie)).await;
    assert_eq!(current_before_logout.status(), StatusCode::OK);

    let logout_response =
        request_empty(&app, Method::DELETE, "/v1/sessions/current", Some(&cookie)).await;
    assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

    let current_after_logout =
        request_empty(&app, Method::GET, "/v1/companies/current", Some(&cookie)).await;
    assert_eq!(current_after_logout.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn company_isolation_blocks_cross_access() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let company_a_response = request_json(
        &app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": "Alpha",
            "slug": "alpha",
            "email": "owner@alpha.test",
            "password": "CorrectPassword1!"
        }),
        None,
    )
    .await;
    assert_eq!(company_a_response.status(), StatusCode::CREATED);
    let company_a_cookie = session_cookie(&company_a_response);
    let company_a_body = json_body(company_a_response).await;

    let company_b_response = request_json(
        &app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": "Bravo",
            "slug": "bravo",
            "email": "owner@bravo.test",
            "password": "CorrectPassword1!"
        }),
        None,
    )
    .await;
    assert_eq!(company_b_response.status(), StatusCode::CREATED);
    let company_b_cookie = session_cookie(&company_b_response);
    let company_b_body = json_body(company_b_response).await;
    let company_b_id = company_b_body["company_id"]
        .as_str()
        .expect("company id should be present")
        .to_string();

    let cross_company_response = request_empty(
        &app,
        Method::GET,
        &format!("/v1/companies/{company_b_id}"),
        Some(&company_a_cookie),
    )
    .await;
    assert!(
        cross_company_response.status() == StatusCode::NOT_FOUND
            || cross_company_response.status() == StatusCode::FORBIDDEN
    );

    let own_company_response = request_empty(
        &app,
        Method::GET,
        &format!(
            "/v1/companies/{}",
            company_a_body["company_id"]
                .as_str()
                .expect("company id should be present")
        ),
        Some(&company_a_cookie),
    )
    .await;
    assert_eq!(own_company_response.status(), StatusCode::OK);

    let company_b_lookup = request_empty(
        &app,
        Method::GET,
        &format!("/v1/companies/{company_b_id}"),
        Some(&company_b_cookie),
    )
    .await;
    assert_eq!(company_b_lookup.status(), StatusCode::OK);
}
