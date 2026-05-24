use std::{collections::BTreeMap, io::Read, path::PathBuf, sync::OnceLock};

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

async fn create_agent(app: &Router, owner_cookie: &str) -> Value {
    let response = request_json(
        app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "team-a",
            "name": "research-agent",
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:1.0.0",
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-4.1-mini"
                    }
                }
            }
        }),
        Some(owner_cookie),
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await
}

#[tokio::test]
async fn owner_can_read_api_write_sync_and_runtime_events_from_audit_stream() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let owner_cookie = sign_up_owner(&app, "audit-owner", "owner@audit.test").await;
    let mut credentials = issue_bootstrap_credentials(&app, &owner_cookie).await;
    register_cluster(&app, &mut credentials).await;

    let created_agent = create_agent(&app, &owner_cookie).await;
    let desired_revision = created_agent["desired_revision"]
        .as_i64()
        .expect("created agent should include desired revision");

    let sync_report = request_json(
        &app,
        Method::POST,
        "/v1/cluster/resources/sync-report",
        json!({
            "kind": "Agent",
            "namespace": "team-a",
            "name": "research-agent",
            "desired_revision": desired_revision,
            "status": "applied"
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(sync_report.status(), StatusCode::NO_CONTENT);

    let runtime_report = request_json(
        &app,
        Method::POST,
        "/v1/cluster/reports/runtime",
        json!({
            "source": {
                "clusterId": credentials.cluster_id,
                "clusterName": "kind-dev"
            },
            "reportedAt": "2026-04-03T13:25:00Z",
            "quotaSnapshots": [],
            "taskExecutionSummaries": [],
            "auditEvents": [{
                "actorType": "operator",
                "actorId": "operator-1",
                "eventType": "runtime.budget_exceeded",
                "outcome": "exceeded",
                "target": {
                    "kind": "Agent",
                    "namespace": "team-a",
                    "name": "research-agent"
                },
                "payload": {
                    "budgetStatus": "exceeded",
                    "action": "pause"
                },
                "occurredAt": "2026-04-03T13:25:00Z"
            }]
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(runtime_report.status(), StatusCode::NO_CONTENT);

    let all_events = request_empty(
        &app,
        Method::GET,
        "/v1/audit/events?limit=20",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(all_events.status(), StatusCode::OK);
    let all_events_body = json_body(all_events).await;
    let items = all_events_body["items"]
        .as_array()
        .expect("audit response should include items array");
    assert!(
        items
            .iter()
            .any(|item| item["eventType"] == "owner-resource-write")
    );
    assert!(items.iter().any(|item| item["eventType"] == "sync-report"));
    assert!(
        items
            .iter()
            .any(|item| item["eventType"] == "runtime.budget_exceeded")
    );

    let owner_write_event = items
        .iter()
        .find(|item| item["eventType"] == "owner-resource-write")
        .expect("owner write event should be present");
    assert_eq!(owner_write_event["actorType"], json!("owner"));
    assert_eq!(owner_write_event["target"]["kind"], json!("Agent"));
    assert_eq!(
        owner_write_event["payload"]["managedResourceAction"],
        json!("create")
    );

    let sync_events = request_empty(
        &app,
        Method::GET,
        "/v1/audit/events?eventType=sync-report&limit=5",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(sync_events.status(), StatusCode::OK);
    let sync_items = json_body(sync_events).await["items"]
        .as_array()
        .expect("sync filter response should include items")
        .clone();
    assert!(!sync_items.is_empty());
    assert!(
        sync_items
            .iter()
            .all(|item| item["eventType"] == "sync-report")
    );

    let runtime_filtered = request_empty(
        &app,
        Method::GET,
        "/v1/audit/events?actorType=operator&targetKind=Agent&limit=5",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(runtime_filtered.status(), StatusCode::OK);
    let runtime_items = json_body(runtime_filtered).await["items"]
        .as_array()
        .expect("runtime filter response should include items")
        .clone();
    assert!(!runtime_items.is_empty());
    assert!(
        runtime_items
            .iter()
            .all(|item| item["actorType"] == "operator")
    );
    assert!(
        runtime_items
            .iter()
            .all(|item| item["target"]["kind"] == "Agent")
    );

    let second_owner_cookie = sign_up_owner(&app, "audit-other", "other-owner@audit.test").await;
    let second_owner_events = request_empty(
        &app,
        Method::GET,
        "/v1/audit/events?limit=20",
        Some(&second_owner_cookie),
        &[],
    )
    .await;
    assert_eq!(second_owner_events.status(), StatusCode::OK);
    assert_eq!(json_body(second_owner_events).await["items"], json!([]));
}
