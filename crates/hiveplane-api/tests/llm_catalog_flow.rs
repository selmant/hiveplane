use std::{path::PathBuf, sync::OnceLock};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use hiveplane_api::{
    Config,
    app::build_app,
    auth::{cluster, session},
    db::postgres,
    state::AppState,
};
use serde_json::{Value, json};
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

#[derive(Debug)]
struct ConnectorCredentials {
    cluster_id: String,
    bootstrap_credential: String,
    cluster_credential: Option<String>,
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
    let bytes = to_bytes(download_response.into_body(), usize::MAX)
        .await
        .expect("bundle bytes");
    let archive = flate2::read::GzDecoder::new(bytes.as_ref());
    let mut tar = tar::Archive::new(archive);
    let mut cluster_id = None;
    let mut bootstrap_credential = None;
    for entry in tar.entries().expect("entries should iterate") {
        let mut entry = entry.expect("entry");
        let path = entry.path().expect("path").to_string_lossy().to_string();
        if !path.ends_with("/values.generated.yaml") {
            continue;
        }
        let mut contents = Vec::new();
        use std::io::Read;
        entry.read_to_end(&mut contents).expect("read values");
        let values_yaml: serde_yaml::Value =
            serde_yaml::from_slice(&contents).expect("generated values should parse");
        cluster_id = values_yaml["controlPlane"]["clusterId"]
            .as_str()
            .map(ToString::to_string);
        bootstrap_credential = values_yaml["controlPlane"]["bootstrapCredential"]
            .as_str()
            .map(ToString::to_string);
    }

    ConnectorCredentials {
        cluster_id: cluster_id.expect("cluster id should be present"),
        bootstrap_credential: bootstrap_credential.expect("bootstrap credential should be present"),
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
            "helm_release_name": "hiveplane"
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
async fn llm_catalog_profiles_can_back_agent_creation() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "llm-owner", "owner@llm.test").await;

    let secret_ref = request_json(
        &app,
        Method::PUT,
        "/v1/llm/secret-refs/openai-credentials",
        json!({
            "name": "openai-credentials",
            "provider": "openai",
            "namespace": "default",
            "secretName": "openai-credentials",
            "description": "default key"
        }),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(secret_ref.status(), StatusCode::OK);

    let profile = request_json(
        &app,
        Method::PUT,
        "/v1/llm/model-profiles/gpt-5-standard",
        json!({
            "name": "gpt-5-standard",
            "provider": "openai",
            "modelName": "gpt-5",
            "defaultSecretRef": "openai-credentials",
            "description": "default profile"
        }),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(profile.status(), StatusCode::OK);

    let create_agent = request_json(
        &app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "default",
            "name": "catalog-agent",
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:1.0.0",
                    "runtime": "python",
                    "model": {
                        "profileRef": "gpt-5-standard",
                        "provider": "openai",
                        "name": "ignored-by-profile"
                    }
                }
            }
        }),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(create_agent.status(), StatusCode::CREATED);
    let created = json_body(create_agent).await;
    assert_eq!(
        created["spec"]["template"]["model"]["profileRef"],
        json!("gpt-5-standard")
    );
    assert_eq!(
        created["spec"]["template"]["model"]["provider"],
        json!("openai")
    );
    assert_eq!(created["spec"]["template"]["model"]["name"], json!("gpt-5"));
    assert_eq!(
        created["spec"]["template"]["model"]["secretRef"],
        json!("openai-credentials")
    );
}

#[tokio::test]
async fn company_shared_quota_updates_and_aggregates_runtime_reports() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "quota-owner", "owner@quota.test").await;

    let mut credentials = issue_bootstrap_credentials(&app, &cookie).await;
    register_cluster(&app, &mut credentials).await;

    let create_agent = request_json(
        &app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "default",
            "name": "agent-a",
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:1.0.0",
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-5"
                    }
                }
            }
        }),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(create_agent.status(), StatusCode::CREATED);

    let put_quota = request_json(
        &app,
        Method::PUT,
        "/v1/companies/current/quota",
        json!({
            "budget": {
                "maxTokensPerHour": 1000,
                "maxCostPerDay": 5.0,
                "action": "pause"
            }
        }),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(put_quota.status(), StatusCode::OK);
    let put_quota_body = json_body(put_quota).await;
    assert_eq!(put_quota_body["budget"]["maxTokensPerHour"], json!(1000));

    let runtime_report = request_json(
        &app,
        Method::POST,
        "/v1/cluster/reports/runtime",
        json!({
            "source": {
                "clusterId": credentials.cluster_id,
                "clusterName": "kind-dev"
            },
            "reportedAt": "2026-05-08T00:00:00Z",
            "quotaSnapshots": [
                {
                    "agent": {
                        "namespace": "default",
                        "agentName": "agent-a"
                    },
                    "budget": null,
                    "currentTokens": 1400,
                    "currentCostUsd": 6.25,
                    "budgetStatus": "ok",
                    "enforcementAction": null,
                    "enforcementReason": null,
                    "sourceKind": "runtime-status",
                    "sourceRef": "agent-a",
                    "capturedAt": "2026-05-08T00:00:00Z"
                }
            ],
            "taskExecutionSummaries": [],
            "auditEvents": [],
            "pendingApprovals": []
        }),
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(runtime_report.status(), StatusCode::NO_CONTENT);

    let get_quota = request_empty(
        &app,
        Method::GET,
        "/v1/companies/current/quota",
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(get_quota.status(), StatusCode::OK);
    let quota_body = json_body(get_quota).await;
    assert_eq!(quota_body["runtime"]["currentTokens"], json!(1400));
    assert_eq!(quota_body["runtime"]["budgetStatus"], json!("exceeded"));

    let decisions = request_empty(
        &app,
        Method::GET,
        "/v1/cluster/decisions?after_revision=0",
        None,
        &connector_headers(&credentials),
    )
    .await;
    assert_eq!(decisions.status(), StatusCode::OK);
    let decisions_body = json_body(decisions).await;
    let items = decisions_body["decisions"]
        .as_array()
        .expect("decisions array should exist");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["action"], json!("pause"));
    assert_eq!(items[0]["kind"], json!("Agent"));
    assert_eq!(items[0]["name"], json!("agent-a"));
}
