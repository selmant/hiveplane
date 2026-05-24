use std::{io::Read, path::PathBuf, sync::OnceLock};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use flate2::read::GzDecoder;
use hiveplane_api::{
    Config,
    app::build_app,
    auth::{cluster, session},
    db::postgres,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::Row;
use tar::Archive;
use tokio::sync::Mutex;
use tower::ServiceExt;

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
    session::migrate_session_store(db.agent())
        .await
        .expect("session store should migrate");
    build_app(std::sync::Arc::new(AppState::with_db(config, db))).expect("test app must build")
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

fn extract_archive_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = Archive::new(GzDecoder::new(bytes));
    let mut files = Vec::new();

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
        files.push((path, contents));
    }

    files
}

#[derive(Debug)]
struct ConnectorCredentials {
    cluster_id: String,
    bootstrap_credential: String,
    cluster_credential: Option<String>,
}

async fn sign_up_owner(app: &Router, slug: &str, email: &str) -> String {
    let signup_response = request_json(
        app,
        Method::POST,
        "/v1/companies",
        json!({
            "display_name": format!("{slug} company"),
            "slug": slug,
            "email": email,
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

    let archive_entries = extract_archive_entries(
        &to_bytes(download_response.into_body(), usize::MAX)
            .await
            .expect("body should be readable"),
    );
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

async fn register_cluster(app: &Router, credentials: &mut ConnectorCredentials) {
    let response = request_json(
        app,
        Method::POST,
        "/v1/cluster/register",
        json!({
            "cluster_name": "kind-dev",
            "namespace": "hiveplane-system",
            "helm_release_name": "hiveplane",
            "kubernetes_version": "v1.31.0",
            "operator_version": "0.18.0"
        }),
        None,
        &connector_headers(credentials),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let response_body = json_body(response).await;
    credentials.cluster_credential = response_body["cluster_credential"]
        .as_str()
        .map(ToString::to_string);
}

async fn create_agent(app: &Router, cookie: &str, namespace: &str, name: &str) {
    let response = request_json(
        app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": namespace,
            "name": name,
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:1.0.0",
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-4o-mini"
                    }
                }
            }
        }),
        Some(cookie),
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
}

async fn count_rows(database_url: &str, table: &str) -> i64 {
    let db = sqlx::PgPool::connect(database_url)
        .await
        .expect("db should connect");
    let row = sqlx::query(&format!("SELECT COUNT(*) AS count FROM {table}"))
        .fetch_one(&db)
        .await
        .expect("count query should work");
    row.get::<i64, _>("count")
}

#[tokio::test]
async fn owner_decision_rejects_unmanaged_target_without_queueing() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url.clone()).await;
    let cookie = sign_up_owner(&app, "decision-miss", "owner@decision-miss.test").await;
    let mut credentials = issue_bootstrap_credentials(&app, &cookie).await;
    register_cluster(&app, &mut credentials).await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/agents/default/missing-agent/pause",
        json!({}),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    assert_eq!(count_rows(&harness.database_url, "task_decisions").await, 0);
    assert_eq!(count_rows(&harness.database_url, "audit_events").await, 0);
}

#[tokio::test]
async fn owner_decision_records_decision_and_audit_for_managed_target() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url.clone()).await;
    let cookie = sign_up_owner(&app, "decision-hit", "owner@decision-hit.test").await;
    create_agent(&app, &cookie, "default", "agent-a").await;
    let mut credentials = issue_bootstrap_credentials(&app, &cookie).await;
    register_cluster(&app, &mut credentials).await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/agents/default/agent-a/pause",
        json!({"reason":"budget trip"}),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let body = json_body(response).await;
    let decision_id = body["decisionId"]
        .as_str()
        .expect("decision id should be present");

    let db = sqlx::PgPool::connect(&harness.database_url)
        .await
        .expect("db should connect");
    let decision_row = sqlx::query(
        r#"
        SELECT kind, namespace, name, action, reason
        FROM task_decisions
        WHERE id::text = $1
        "#,
    )
    .bind(decision_id)
    .fetch_one(&db)
    .await
    .expect("decision row should exist");
    assert_eq!(decision_row.get::<String, _>("kind"), "Agent");
    assert_eq!(decision_row.get::<String, _>("namespace"), "default");
    assert_eq!(decision_row.get::<String, _>("name"), "agent-a");
    assert_eq!(decision_row.get::<String, _>("action"), "pause");
    assert_eq!(
        decision_row.get::<Option<String>, _>("reason").as_deref(),
        Some("budget trip")
    );

    let audit_row = sqlx::query(
        r#"
        SELECT event_type, target_kind, payload_json
        FROM audit_events
        WHERE event_type = 'owner-decision'
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .fetch_one(&db)
    .await
    .expect("audit row should exist");
    assert_eq!(audit_row.get::<String, _>("target_kind"), "Agent");
    let payload: Value = audit_row.get("payload_json");
    assert_eq!(payload["action"], json!("pause"));
    assert_eq!(payload["reason"], json!("budget trip"));
}
