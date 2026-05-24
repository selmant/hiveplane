use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use hiveplane_api::{
    Config,
    app::build_app,
    config::BillingConfig,
    db::postgres::{self, PostgresRepository},
    state::AppState,
};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tower::ServiceExt;
use uuid::Uuid;

mod support {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/mod.rs"));
}

fn docker_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn build_test_config(database_url: String, billing: Option<BillingConfig>) -> Config {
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
        billing,
    }
}

async fn build_test_app(
    database_url: String,
    billing: Option<BillingConfig>,
) -> (Router, PostgresRepository) {
    let config = build_test_config(database_url, billing);
    let db = postgres::connect_and_migrate(&config.database_url)
        .await
        .expect("test database should migrate");
    hiveplane_api::auth::session::migrate_session_store(db.agent())
        .await
        .expect("session store should migrate");
    let app =
        build_app(Arc::new(AppState::with_db(config, db.clone()))).expect("test app must build");
    (app, db)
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

async fn request_form(
    app: &Router,
    method: Method,
    uri: &str,
    payload: &str,
) -> axum::response::Response {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(payload.to_string()))
        .expect("form request should build");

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

fn live_billing_config() -> BillingConfig {
    BillingConfig {
        iyzico_api_key: "sandbox-api-key".to_string(),
        iyzico_secret_key: "sandbox-secret-key".to_string(),
        iyzico_base_url: "https://sandbox-api.iyzipay.com".to_string(),
        iyzico_callback_url: "https://app.example.test/v1/billing/hosted-return".to_string(),
        iyzico_locale: "en".to_string(),
        iyzico_plan_launch: "launch-ref".to_string(),
        iyzico_plan_growth: "growth-ref".to_string(),
        iyzico_plan_scale: "scale-ref".to_string(),
    }
}

async fn signup_company(app: &Router, slug: &str, email: &str) -> (String, Value) {
    let response = request_json(
        app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": format!("{slug} company"),
            "slug": slug,
            "email": email,
            "password": "correct-password"
        }),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let cookie = session_cookie(&response);
    let body = json_body(response).await;
    (cookie, body)
}

#[tokio::test]
async fn billing_checkout_rejects_unauthenticated_requests() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, _) = build_test_app(harness.database_url, Some(live_billing_config())).await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/billing/checkout",
        json!({
            "plan_id": "launch",
            "buyer_name": "Ada Lovelace",
            "phone": "+15555550123"
        }),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn billing_checkout_rejects_unknown_plan_ids_before_network_calls() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, _) = build_test_app(harness.database_url, Some(live_billing_config())).await;
    let (cookie, _) = signup_company(&app, "billing-unknown-plan", "owner@billing.test").await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/billing/checkout",
        json!({
            "plan_id": "enterprise",
            "buyer_name": "Ada Lovelace",
            "phone": "+15555550123"
        }),
        Some(&cookie),
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = json_body(response).await;
    assert_eq!(
        body["error"],
        json!("invalid request: unknown billing plan")
    );
}

#[tokio::test]
async fn billing_finalize_rejects_unknown_tokens_before_provider_lookup() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, _) = build_test_app(harness.database_url, Some(live_billing_config())).await;
    let (cookie, _) = signup_company(&app, "billing-missing-token", "owner@missing.test").await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/billing/checkout/finalize",
        json!({ "token": "missing-token" }),
        Some(&cookie),
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = json_body(response).await;
    assert_eq!(
        body["error"],
        json!("invalid request: checkout session not found")
    );
}

#[tokio::test]
async fn billing_finalize_rejects_cross_company_checkout_tokens() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, db) = build_test_app(harness.database_url, Some(live_billing_config())).await;
    let (_company_a_cookie, company_a_body) =
        signup_company(&app, "billing-alpha", "owner@alpha.test").await;
    let (company_b_cookie, _) = signup_company(&app, "billing-bravo", "owner@bravo.test").await;

    let company_a_id = Uuid::parse_str(
        company_a_body["company_id"]
            .as_str()
            .expect("company id should be string"),
    )
    .expect("company id should parse");

    sqlx::query(
        r#"
        INSERT INTO billing_checkout_sessions (
            token,
            company_id,
            plan_id,
            status,
            conversation_id,
            payment_page_url,
            raw_initialize_payload,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind("company-a-token")
    .bind(company_a_id)
    .bind("launch")
    .bind("initialized")
    .bind("conv-a")
    .bind("https://sandbox-api.iyzipay.com/example")
    .bind(json!({"status": "success"}))
    .execute(db.agent())
    .await
    .expect("checkout session insert should succeed");

    let response = request_json(
        &app,
        Method::POST,
        "/v1/billing/checkout/finalize",
        json!({ "token": "company-a-token" }),
        Some(&company_b_cookie),
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = json_body(response).await;
    assert_eq!(
        body["error"],
        json!("invalid request: checkout session does not belong to company")
    );
}

#[tokio::test]
async fn billing_finalize_reads_checkout_token_from_return_cookie() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, db) = build_test_app(harness.database_url, Some(live_billing_config())).await;
    let (_company_a_cookie, company_a_body) =
        signup_company(&app, "billing-cookie-alpha", "owner@cookie-alpha.test").await;
    let (company_b_cookie, _) =
        signup_company(&app, "billing-cookie-bravo", "owner@cookie-bravo.test").await;

    let company_a_id = Uuid::parse_str(
        company_a_body["company_id"]
            .as_str()
            .expect("company id should be string"),
    )
    .expect("company id should parse");

    sqlx::query(
        r#"
        INSERT INTO billing_checkout_sessions (
            token,
            company_id,
            plan_id,
            status,
            conversation_id,
            payment_page_url,
            raw_initialize_payload,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind("cookie-only-token")
    .bind(company_a_id)
    .bind("launch")
    .bind("initialized")
    .bind("conv-cookie")
    .bind("https://sandbox-api.iyzipay.com/example")
    .bind(json!({"status": "success"}))
    .execute(db.agent())
    .await
    .expect("checkout session insert should succeed");

    let response = request_json(
        &app,
        Method::POST,
        "/v1/billing/checkout/finalize",
        json!({}),
        Some(&format!(
            "{company_b_cookie}; hiveplane_billing_checkout=cookie-only-token"
        )),
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response
            .headers()
            .get(header::SET_COOKIE)
            .expect("set-cookie should be present")
            .to_str()
            .expect("set-cookie should be utf8"),
        "hiveplane_billing_checkout=; Max-Age=0; Path=/; HttpOnly; SameSite=Lax"
    );
    let body = json_body(response).await;
    assert_eq!(
        body["error"],
        json!("invalid request: checkout session does not belong to company")
    );
}

#[tokio::test]
async fn hosted_return_redirect_accepts_posted_token_and_status() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let (app, _) = build_test_app(harness.database_url, Some(live_billing_config())).await;

    let response = request_form(
        &app,
        Method::POST,
        "/v1/billing/hosted-return",
        "token=tok_123&status=success&conversationId=conv-1",
    )
    .await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        response
            .headers()
            .get(header::LOCATION)
            .expect("location header should exist"),
        "/billing/return?status=success&conversationId=conv-1"
    );
    assert_eq!(
        response
            .headers()
            .get(header::SET_COOKIE)
            .expect("set-cookie should exist")
            .to_str()
            .expect("set-cookie should be utf8"),
        "hiveplane_billing_checkout=tok_123; Max-Age=600; Path=/; HttpOnly; SameSite=Lax"
    );
}
