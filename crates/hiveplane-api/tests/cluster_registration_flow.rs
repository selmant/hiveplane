use std::{
    collections::BTreeMap,
    io::Read,
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use flate2::read::GzDecoder;
pub use hiveplane_api as api;
pub use hiveplane_api::{
    Config,
    app::build_app,
    auth::{cluster, session},
    db::postgres,
    state::AppState,
};
use serde_json::{Value, json};
use tar::Archive;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;
use tower::ServiceExt;

#[allow(dead_code)]
mod support;

fn docker_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct TestApp {
    app: Router,
    state: Arc<AppState>,
}

#[derive(Debug)]
struct ConnectorCredentials {
    cluster_id: String,
    bootstrap_credential: String,
    cluster_credential: Option<String>,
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

async fn build_test_app(database_url: String) -> TestApp {
    let config = build_test_config(database_url);
    let db = postgres::connect_and_migrate(&config.database_url)
        .await
        .expect("test database should migrate");
    session::migrate_session_store(db.agent())
        .await
        .expect("session store should migrate");
    let state = Arc::new(AppState::with_db(config, db));
    let app = build_app(state.clone()).expect("test app must build");

    TestApp { app, state }
}

async fn request_json(
    app: &Router,
    method: Method,
    uri: &str,
    payload: Value,
    cookie: Option<&str>,
    headers: &[(&str, &str)],
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");

    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }

    for (name, value) in headers {
        builder = builder.header(*name, *value);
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
    headers: &[(&str, &str)],
) -> axum::response::Response {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }

    for (name, value) in headers {
        builder = builder.header(*name, *value);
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

async fn body_bytes(response: axum::response::Response) -> Vec<u8> {
    to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body should be readable")
        .to_vec()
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

fn extract_archive_entries(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = Archive::new(GzDecoder::new(bytes));
    let mut files = BTreeMap::new();

    for entry in archive.entries().expect("entries should iterate") {
        let mut entry = entry.expect("entry should read");
        let path = entry
            .path()
            .expect("archive path should be present")
            .to_string_lossy()
            .to_string();
        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .expect("entry contents should read");
        files.insert(path, contents);
    }

    files
}

async fn sign_up_owner(app: &Router) -> String {
    let signup_response = request_json(
        app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": "Connector Company",
            "slug": "connector-company",
            "email": "owner@connector.test",
            "password": "CorrectPassword1!"
        }),
        None,
        &[],
    )
    .await;
    assert_eq!(signup_response.status(), StatusCode::CREATED);

    session_cookie(&signup_response)
}

async fn issue_bootstrap_credentials(app: &Router, cookie: &str) -> ConnectorCredentials {
    let download_response = request_empty(
        app,
        Method::POST,
        "/v1/bootstrap/bundle/download",
        Some(cookie),
        &[],
    )
    .await;
    assert_eq!(download_response.status(), StatusCode::OK);

    let archive_entries = extract_archive_entries(&body_bytes(download_response).await);
    let generated_values = archive_entries
        .iter()
        .find(|(path, _)| path.ends_with("/values.generated.yaml"))
        .map(|(_, contents)| contents)
        .expect("generated values should be present");
    let values_yaml: serde_yaml::Value =
        serde_yaml::from_slice(generated_values).expect("generated values should parse");

    ConnectorCredentials {
        cluster_id: values_yaml["controlPlane"]["clusterId"]
            .as_str()
            .expect("cluster id should be present")
            .to_string(),
        bootstrap_credential: values_yaml["controlPlane"]["bootstrapCredential"]
            .as_str()
            .expect("bootstrap credential should be present")
            .to_string(),
        cluster_credential: None,
    }
}

async fn current_cluster_status(app: &Router, cookie: &str) -> Value {
    let response = request_empty(app, Method::GET, "/v1/clusters/current", Some(cookie), &[]).await;
    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

fn connector_headers(credentials: &ConnectorCredentials) -> [(&str, &str); 2] {
    [
        (cluster::CLUSTER_ID_HEADER, credentials.cluster_id.as_str()),
        (
            cluster::CLUSTER_CREDENTIAL_HEADER,
            credentials
                .cluster_credential
                .as_deref()
                .unwrap_or(credentials.bootstrap_credential.as_str()),
        ),
    ]
}

#[tokio::test]
async fn cluster_can_register_and_heartbeat() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let test_app = build_test_app(harness.database_url).await;

    let cookie = sign_up_owner(&test_app.app).await;
    let mut credentials = issue_bootstrap_credentials(&test_app.app, &cookie).await;

    let register_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/register",
        json!({
            "cluster_name": "kind-dev",
            "namespace": "hiveplane-system",
            "helm_release_name": "hiveplane-dev",
            "kubernetes_version": "v1.31.0",
            "operator_version": "0.16.0"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(register_response.status(), StatusCode::OK);
    let register_body = json_body(register_response).await;
    assert_eq!(register_body["cluster_id"], json!(credentials.cluster_id));
    assert_eq!(register_body["cluster_name"], json!("kind-dev"));
    assert_eq!(register_body["namespace"], json!("hiveplane-system"));
    assert_eq!(register_body["helm_release_name"], json!("hiveplane-dev"));
    assert_eq!(register_body["kubernetes_version"], json!("v1.31.0"));
    assert_eq!(register_body["operator_version"], json!("0.16.0"));
    assert!(register_body["cluster_credential"].is_string());
    assert!(register_body["registered_at"].is_string());
    assert!(register_body["last_heartbeat_at"].is_string());
    credentials.cluster_credential = register_body["cluster_credential"]
        .as_str()
        .map(ToString::to_string);

    let heartbeat_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/heartbeat",
        json!({
            "kubernetes_version": "v1.31.1",
            "operator_version": "0.16.1"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(heartbeat_response.status(), StatusCode::OK);
    let heartbeat_body = json_body(heartbeat_response).await;
    assert_eq!(heartbeat_body["cluster_id"], json!(credentials.cluster_id));
    assert_eq!(heartbeat_body["cluster_name"], json!("kind-dev"));
    assert_eq!(heartbeat_body["namespace"], json!("hiveplane-system"));
    assert_eq!(heartbeat_body["helm_release_name"], json!("hiveplane-dev"));
    assert_eq!(heartbeat_body["kubernetes_version"], json!("v1.31.1"));
    assert_eq!(heartbeat_body["operator_version"], json!("0.16.1"));
    assert_eq!(
        heartbeat_body["registered_at"],
        register_body["registered_at"].clone()
    );
    assert!(heartbeat_body["last_heartbeat_at"].is_string());
}

#[tokio::test]
async fn owner_sees_pending_healthy_and_stale_cluster_status() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let test_app = build_test_app(harness.database_url).await;

    let cookie = sign_up_owner(&test_app.app).await;
    let mut credentials = issue_bootstrap_credentials(&test_app.app, &cookie).await;

    let pending_status = current_cluster_status(&test_app.app, &cookie).await;
    assert_eq!(pending_status["cluster_id"], json!(credentials.cluster_id));
    assert_eq!(pending_status["connection_health"], json!("pending"));
    assert!(pending_status["registered_at"].is_null());
    assert!(pending_status["last_heartbeat_at"].is_null());

    let register_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/register",
        json!({
            "cluster_name": "kind-dev",
            "namespace": "hiveplane-system",
            "helm_release_name": "hiveplane-dev",
            "kubernetes_version": "v1.31.0",
            "operator_version": "0.16.0"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(register_response.status(), StatusCode::OK);
    let register_body = json_body(register_response).await;
    credentials.cluster_credential = register_body["cluster_credential"]
        .as_str()
        .map(ToString::to_string);

    let heartbeat_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/heartbeat",
        json!({
            "kubernetes_version": "v1.31.1",
            "operator_version": "0.16.1"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(heartbeat_response.status(), StatusCode::OK);

    let healthy_status = current_cluster_status(&test_app.app, &cookie).await;
    assert_eq!(healthy_status["connection_health"], json!("healthy"));
    assert_eq!(healthy_status["cluster_name"], json!("kind-dev"));
    assert_eq!(healthy_status["namespace"], json!("hiveplane-system"));
    assert_eq!(healthy_status["helm_release_name"], json!("hiveplane-dev"));
    assert_eq!(healthy_status["kubernetes_version"], json!("v1.31.1"));
    assert_eq!(healthy_status["operator_version"], json!("0.16.1"));
    assert!(healthy_status["registered_at"].is_string());
    assert!(healthy_status["last_heartbeat_at"].is_string());

    let stale_at = OffsetDateTime::now_utc()
        - Duration::seconds(test_app.state.config.heartbeat_grace_secs + 5);
    sqlx::query(
        r#"
        UPDATE clusters
        SET registered_at = $2, last_heartbeat_at = $2, updated_at = $2
        WHERE cluster_id = $1
        "#,
    )
    .bind(uuid::Uuid::parse_str(&credentials.cluster_id).expect("cluster id should parse"))
    .bind(stale_at)
    .execute(test_app.state.db.agent())
    .await
    .expect("cluster timestamps should update");

    let stale_status = current_cluster_status(&test_app.app, &cookie).await;
    assert_eq!(stale_status["connection_health"], json!("stale"));
    assert_eq!(stale_status["cluster_name"], json!("kind-dev"));
    assert!(stale_status["registered_at"].is_string());
    assert!(stale_status["last_heartbeat_at"].is_string());
}

#[tokio::test]
async fn invalid_connector_secret_is_rejected() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let test_app = build_test_app(harness.database_url).await;

    let cookie = sign_up_owner(&test_app.app).await;
    let credentials = issue_bootstrap_credentials(&test_app.app, &cookie).await;
    let invalid_headers = [
        (cluster::CLUSTER_ID_HEADER, credentials.cluster_id.as_str()),
        (cluster::CLUSTER_CREDENTIAL_HEADER, "wrong-secret"),
    ];

    let register_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/register",
        json!({
            "cluster_name": "kind-dev",
            "namespace": "hiveplane-system",
            "helm_release_name": "hiveplane-dev",
            "kubernetes_version": "v1.31.0",
            "operator_version": "0.16.0"
        }),
        None,
        &invalid_headers,
    )
    .await;

    assert_eq!(register_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bootstrap_credential_is_rejected_after_registration() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let test_app = build_test_app(harness.database_url).await;

    let cookie = sign_up_owner(&test_app.app).await;
    let mut credentials = issue_bootstrap_credentials(&test_app.app, &cookie).await;
    let bootstrap_headers = [
        (cluster::CLUSTER_ID_HEADER, credentials.cluster_id.as_str()),
        (
            cluster::CLUSTER_CREDENTIAL_HEADER,
            credentials.bootstrap_credential.as_str(),
        ),
    ];

    let register_response = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/register",
        json!({
            "cluster_name": "kind-dev",
            "namespace": "hiveplane-system",
            "helm_release_name": "hiveplane-dev",
            "kubernetes_version": "v1.31.0",
            "operator_version": "0.16.0"
        }),
        None,
        &bootstrap_headers,
    )
    .await;
    assert_eq!(register_response.status(), StatusCode::OK);
    let register_body = json_body(register_response).await;
    credentials.cluster_credential = register_body["cluster_credential"]
        .as_str()
        .map(ToString::to_string);

    let bootstrap_heartbeat = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/heartbeat",
        json!({
            "kubernetes_version": "v1.31.1",
            "operator_version": "0.16.1"
        }),
        None,
        &bootstrap_headers,
    )
    .await;
    assert_eq!(bootstrap_heartbeat.status(), StatusCode::UNAUTHORIZED);

    let steady_state_heartbeat = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/heartbeat",
        json!({
            "kubernetes_version": "v1.31.1",
            "operator_version": "0.16.1"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(steady_state_heartbeat.status(), StatusCode::OK);
}
