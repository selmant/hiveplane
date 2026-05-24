use std::{collections::BTreeMap, io::Read, path::PathBuf, sync::OnceLock};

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
use tokio::sync::Mutex;
use tower::ServiceExt;

#[allow(dead_code)]
mod support;

struct TestApp {
    app: Router,
}

#[derive(Debug)]
struct ConnectorCredentials {
    cluster_id: String,
    bootstrap_credential: String,
    cluster_credential: Option<String>,
}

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

async fn build_test_app(database_url: String) -> TestApp {
    let config = build_test_config(database_url);
    let db = postgres::connect_and_migrate(&config.database_url)
        .await
        .expect("test database should migrate");
    session::migrate_session_store(db.agent())
        .await
        .expect("session store should migrate");
    let state = AppState::with_db(config, db);
    let app = build_app(std::sync::Arc::new(state)).expect("test app must build");

    TestApp { app }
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

#[tokio::test]
async fn owner_can_read_recent_and_task_scoped_history_from_hosted_summaries() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let test_app = build_test_app(harness.database_url).await;

    let owner_cookie = sign_up_owner(&test_app.app, "history-owner", "owner@history.test").await;
    let mut credentials = issue_bootstrap_credentials(&test_app.app, &owner_cookie).await;
    register_cluster(&test_app.app, &mut credentials).await;

    let empty_recent = request_empty(
        &test_app.app,
        Method::GET,
        "/v1/tasks/history/recent",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(empty_recent.status(), StatusCode::OK);
    assert_eq!(json_body(empty_recent).await["items"], json!([]));

    let runtime_report = request_json(
        &test_app.app,
        Method::POST,
        "/v1/cluster/reports/runtime",
        json!({
            "source": {
                "clusterId": credentials.cluster_id,
                "clusterName": "kind-dev"
            },
            "reportedAt": "2026-04-03T13:10:00Z",
            "quotaSnapshots": [],
            "taskExecutionSummaries": [
                {
                    "task": {
                        "namespace": "team-a",
                        "agentName": "research-agent",
                        "taskName": "research-task",
                        "historyRef": "team-a/research-agent/research-task/2-200.jsonl",
                        "attempt": 2
                    },
                    "lastRunCostUsd": 1.25,
                    "lastRunDurationSecs": 32.0,
                    "runCount": 4,
                    "recovery": {
                        "mode": "resume",
                        "detail": "Recovered from previous assignment"
                    },
                    "budget": {
                        "tokensUsed": 2100,
                        "costUsedUsd": 1.25,
                        "budgetAction": "throttle"
                    },
                    "summaryTimestamp": "2026-04-03T13:10:00Z",
                    "capturedAt": "2026-04-03T13:10:00Z"
                },
                {
                    "task": {
                        "namespace": "team-b",
                        "agentName": "ops-agent",
                        "taskName": "ops-task",
                        "historyRef": "team-b/ops-agent/ops-task/1-150.jsonl",
                        "attempt": 1
                    },
                    "lastRunCostUsd": 0.22,
                    "lastRunDurationSecs": 10.5,
                    "runCount": 1,
                    "recovery": {
                        "mode": null,
                        "detail": null
                    },
                    "budget": {
                        "tokensUsed": 310,
                        "costUsedUsd": 0.22,
                        "budgetAction": "pause"
                    },
                    "summaryTimestamp": "2026-04-03T13:06:00Z",
                    "capturedAt": "2026-04-03T13:06:00Z"
                },
                {
                    "task": {
                        "namespace": "team-a",
                        "agentName": "research-agent",
                        "taskName": "research-task",
                        "historyRef": "team-a/research-agent/research-task/1-100.jsonl",
                        "attempt": 1
                    },
                    "lastRunCostUsd": 0.90,
                    "lastRunDurationSecs": 28.0,
                    "runCount": 3,
                    "recovery": {
                        "mode": null,
                        "detail": null
                    },
                    "budget": {
                        "tokensUsed": 1800,
                        "costUsedUsd": 0.90,
                        "budgetAction": "pause"
                    },
                    "summaryTimestamp": "2026-04-03T13:05:00Z",
                    "capturedAt": "2026-04-03T13:05:00Z"
                }
            ],
            "auditEvents": []
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(runtime_report.status(), StatusCode::NO_CONTENT);

    let recent = request_empty(
        &test_app.app,
        Method::GET,
        "/v1/tasks/history/recent?limit=2",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(recent.status(), StatusCode::OK);
    let recent_body = json_body(recent).await;
    let recent_items = recent_body["items"]
        .as_array()
        .expect("recent history should be an array");
    assert_eq!(recent_items.len(), 2);
    assert_eq!(recent_items[0]["task"]["taskName"], json!("research-task"));
    assert_eq!(
        recent_items[0]["task"]["historyRef"],
        json!("team-a/research-agent/research-task/2-200.jsonl")
    );
    assert_eq!(recent_items[0]["recovery"]["mode"], json!("resume"));
    assert_eq!(recent_items[0]["budget"]["budgetAction"], json!("throttle"));
    assert_eq!(recent_items[1]["task"]["taskName"], json!("ops-task"));

    let scoped = request_empty(
        &test_app.app,
        Method::GET,
        "/v1/tasks/team-a/research-task/history?limit=5",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(scoped.status(), StatusCode::OK);
    let scoped_body = json_body(scoped).await;
    let scoped_items = scoped_body["items"]
        .as_array()
        .expect("task history should be an array");
    assert_eq!(scoped_items.len(), 2);
    assert_eq!(scoped_items[0]["task"]["namespace"], json!("team-a"));
    assert_eq!(scoped_items[0]["task"]["taskName"], json!("research-task"));
    assert_eq!(scoped_items[0]["task"]["attempt"], json!(2));
    assert_eq!(scoped_items[1]["task"]["attempt"], json!(1));
}
