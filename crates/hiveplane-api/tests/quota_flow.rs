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

async fn latest_quota_update_audit_event(database_url: &str) -> (String, String, Value) {
    let audit_db = sqlx::PgPool::connect(database_url)
        .await
        .expect("audit query db should connect");
    let row = sqlx::query(
        r#"
        SELECT actor_type, target_kind, payload_json
        FROM audit_events
        WHERE event_type = 'owner-quota-update'
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .fetch_one(&audit_db)
    .await
    .expect("owner-quota-update event should exist");
    audit_db.close().await;

    (
        row.get("actor_type"),
        row.get("target_kind"),
        row.get("payload_json"),
    )
}

#[tokio::test]
async fn owner_can_update_quota_and_read_budget_plus_runtime_snapshot() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url.clone()).await;

    let owner_cookie = sign_up_owner(&app, "quota-owner", "owner@quota.test").await;
    let mut credentials = issue_bootstrap_credentials(&app, &owner_cookie).await;
    register_cluster(&app, &mut credentials).await;

    let create_agent = request_json(
        &app,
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
                },
                "budget": {
                    "maxTokensPerHour": 10000,
                    "maxCostPerDay": 15.0,
                    "action": "pause",
                    "allowedModels": ["gpt-4.1-mini"]
                }
            }
        }),
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(create_agent.status(), StatusCode::CREATED);
    let created_agent_body = json_body(create_agent).await;
    let initial_revision = created_agent_body["desired_revision"]
        .as_i64()
        .expect("created agent should include desired revision");

    let runtime_report = request_json(
        &app,
        Method::POST,
        "/v1/cluster/reports/runtime",
        json!({
            "source": {
                "clusterId": credentials.cluster_id,
                "clusterName": "kind-dev"
            },
            "reportedAt": "2026-04-03T13:00:00Z",
            "quotaSnapshots": [{
                "agent": {
                    "namespace": "team-a",
                    "agentName": "research-agent"
                },
                "budget": null,
                "currentTokens": 4200,
                "currentCostUsd": 6.75,
                "budgetStatus": "ok",
                "enforcementAction": null,
                "enforcementReason": null,
                "sourceKind": "runtime-status",
                "sourceRef": "status-42",
                "capturedAt": "2026-04-03T13:00:00Z"
            }],
            "taskExecutionSummaries": [],
            "auditEvents": []
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(runtime_report.status(), StatusCode::NO_CONTENT);

    let quota_read = request_empty(
        &app,
        Method::GET,
        "/v1/agents/team-a/research-agent/quota",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(quota_read.status(), StatusCode::OK);
    let quota_read_body = json_body(quota_read).await;
    assert_eq!(quota_read_body["desiredRevision"], json!(initial_revision));
    assert_eq!(quota_read_body["budget"]["maxTokensPerHour"], json!(10000));
    assert_eq!(quota_read_body["budget"]["maxCostPerDay"], json!(15.0));
    assert_eq!(quota_read_body["budget"]["action"], json!("pause"));
    assert_eq!(quota_read_body["runtime"]["currentTokens"], json!(4200));
    assert_eq!(quota_read_body["runtime"]["currentCostUsd"], json!(6.75));
    assert_eq!(quota_read_body["runtime"]["budgetStatus"], json!("ok"));
    assert_eq!(quota_read_body["runtime"]["sourceRef"], json!("status-42"));

    let quota_update = request_json(
        &app,
        Method::PUT,
        "/v1/agents/team-a/research-agent/quota",
        json!({
            "budget": {
                "maxTokensPerHour": 15000,
                "maxCostPerDay": 25.0,
                "action": "throttle",
                "allowedModels": ["gpt-4.1-mini", "gpt-4.1"]
            }
        }),
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(quota_update.status(), StatusCode::OK);
    let quota_update_body = json_body(quota_update).await;
    let updated_revision = quota_update_body["desiredRevision"]
        .as_i64()
        .expect("updated quota should include desired revision");
    assert!(updated_revision > initial_revision);
    assert_eq!(
        quota_update_body["budget"]["maxTokensPerHour"],
        json!(15000)
    );
    assert_eq!(quota_update_body["budget"]["maxCostPerDay"], json!(25.0));
    assert_eq!(quota_update_body["budget"]["action"], json!("throttle"));
    assert_eq!(
        quota_update_body["budget"]["allowedModels"],
        json!(["gpt-4.1-mini", "gpt-4.1"])
    );
    assert_eq!(quota_update_body["runtime"]["currentCostUsd"], json!(6.75));

    let agent_after_quota_update = request_empty(
        &app,
        Method::GET,
        "/v1/agents/team-a/research-agent",
        Some(&owner_cookie),
        &[],
    )
    .await;
    assert_eq!(agent_after_quota_update.status(), StatusCode::OK);
    let agent_body = json_body(agent_after_quota_update).await;
    assert_eq!(
        agent_body["spec"]["template"]["image"],
        json!("ghcr.io/hiveplane/research-agent:1.0.0")
    );
    assert_eq!(
        agent_body["spec"]["budget"]["maxTokensPerHour"],
        json!(15000)
    );
    assert_eq!(agent_body["spec"]["budget"]["maxCostPerDay"], json!(25.0));
    assert_eq!(agent_body["spec"]["budget"]["action"], json!("throttle"));
    assert_eq!(
        agent_body["spec"]["budget"]["allowedModels"],
        json!(["gpt-4.1-mini", "gpt-4.1"])
    );

    let (actor_type, target_kind, payload) =
        latest_quota_update_audit_event(&harness.database_url).await;
    assert_eq!(actor_type, "owner");
    assert_eq!(target_kind, "Agent");
    assert_eq!(payload["managedResourceAction"], json!("quota-update"));
    assert_eq!(payload["desiredRevision"], json!(updated_revision));
    let changed_fields = payload["changedBudgetFields"]
        .as_array()
        .expect("changedBudgetFields should be an array");
    assert!(
        changed_fields
            .iter()
            .any(|field| field.as_str() == Some("maxTokensPerHour"))
    );
    assert!(
        changed_fields
            .iter()
            .any(|field| field.as_str() == Some("maxCostPerDay"))
    );
    assert!(
        changed_fields
            .iter()
            .any(|field| field.as_str() == Some("action"))
    );
    assert!(
        changed_fields
            .iter()
            .any(|field| field.as_str() == Some("allowedModels"))
    );
}
