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

async fn create_agent(app: &Router, cookie: &str, image: &str) -> Value {
    let response = request_json(
        app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "team-a",
            "name": "research-agent",
            "spec": {
                "template": {
                    "image": image,
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-4.1-mini"
                    }
                }
            }
        }),
        Some(cookie),
        &[],
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await
}

async fn create_task(app: &Router, cookie: &str, prompt: &str) -> Value {
    let response = request_json(
        app,
        Method::POST,
        "/v1/agent-tasks",
        json!({
            "namespace": "team-a",
            "name": "research-task",
            "spec": {
                "agentRef": "research-agent",
                "input": {
                    "prompt": prompt
                },
                "timeout": "10m",
                "retries": 1
            }
        }),
        Some(cookie),
        &[],
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await
}

async fn update_task(app: &Router, cookie: &str, prompt: &str) -> Value {
    let response = request_json(
        app,
        Method::PUT,
        "/v1/agent-tasks/team-a/research-task",
        json!({
            "spec": {
                "agentRef": "research-agent",
                "input": {
                    "prompt": prompt
                },
                "timeout": "15m",
                "retries": 2
            }
        }),
        Some(cookie),
        &[],
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

async fn delete_task(app: &Router, cookie: &str) -> Value {
    let response = request_empty(
        app,
        Method::DELETE,
        "/v1/agent-tasks/team-a/research-task",
        Some(cookie),
        &[],
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

async fn get_task(app: &Router, cookie: &str) -> axum::response::Response {
    request_empty(
        app,
        Method::GET,
        "/v1/agent-tasks/team-a/research-task",
        Some(cookie),
        &[],
    )
    .await
}

async fn fetch_sync(
    app: &Router,
    credentials: &ConnectorCredentials,
    after_revision: i64,
) -> Value {
    let response = request_empty(
        app,
        Method::GET,
        &format!("/v1/cluster/resources/sync?after_revision={after_revision}"),
        None,
        &connector_headers(credentials),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

async fn report_sync(
    app: &Router,
    credentials: &ConnectorCredentials,
    kind: &str,
    name: &str,
    desired_revision: i64,
    status: &str,
    error: Option<&str>,
) {
    let response = request_json(
        app,
        Method::POST,
        "/v1/cluster/resources/sync-report",
        json!({
            "kind": kind,
            "namespace": "team-a",
            "name": name,
            "desired_revision": desired_revision,
            "status": status,
            "error": error
        }),
        None,
        &connector_headers(credentials),
    )
    .await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

fn find_delta<'a>(items: &'a [Value], kind: &str, name: &str) -> &'a Value {
    items
        .iter()
        .find(|item| item["kind"] == kind && item["name"] == name)
        .unwrap_or_else(|| panic!("missing {kind} delta for {name}: {items:?}"))
}

#[tokio::test]
async fn cluster_can_fetch_desired_state_deltas_for_agent_and_task() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let cookie = sign_up_owner(&app, "sync-owner", "owner@sync.test").await;
    let mut credentials = issue_bootstrap_credentials(&app, &cookie).await;
    register_cluster(&app, &mut credentials).await;

    let created_agent = create_agent(&app, &cookie, "ghcr.io/hiveplane/research-agent:1.0.0").await;
    let agent_revision = created_agent["desired_revision"]
        .as_i64()
        .expect("agent revision should exist");
    let created_task = create_task(&app, &cookie, "Summarize the incident report.").await;
    let task_revision = created_task["desired_revision"]
        .as_i64()
        .expect("task revision should exist");

    let initial_sync = fetch_sync(&app, &credentials, 0).await;
    let initial_items = initial_sync["items"]
        .as_array()
        .expect("sync response should include items");
    assert_eq!(initial_sync["next_revision"], json!(task_revision));
    assert_eq!(initial_items.len(), 2);
    assert_eq!(
        find_delta(initial_items, "Agent", "research-agent")["spec"],
        created_agent["spec"]
    );
    assert_eq!(
        find_delta(initial_items, "AgentTask", "research-task")["spec"],
        created_task["spec"]
    );
    assert_eq!(
        find_delta(initial_items, "AgentTask", "research-task")["annotations"],
        json!({ "hiveplane.dev/requested-by": "owner@sync.test" })
    );

    report_sync(
        &app,
        &credentials,
        "Agent",
        "research-agent",
        agent_revision,
        "applied",
        None,
    )
    .await;
    report_sync(
        &app,
        &credentials,
        "AgentTask",
        "research-task",
        task_revision,
        "applied",
        None,
    )
    .await;

    let applied = json_body(get_task(&app, &cookie).await).await;
    assert_eq!(applied["sync_state"], json!("applied"));
    assert_eq!(applied["last_sync_error"], Value::Null);
    assert!(applied["last_synced_at"].as_str().is_some());

    let updated_task =
        update_task(&app, &cookie, "Summarize and classify the incident report.").await;
    let updated_revision = updated_task["desired_revision"]
        .as_i64()
        .expect("updated task revision should exist");
    assert!(updated_revision > task_revision);

    let updated_sync = fetch_sync(&app, &credentials, task_revision).await;
    assert_eq!(updated_sync["next_revision"], json!(updated_revision));
    let updated_items = updated_sync["items"]
        .as_array()
        .expect("updated sync should include items");
    assert_eq!(updated_items.len(), 1);
    assert_eq!(updated_items[0]["kind"], json!("AgentTask"));
    assert_eq!(updated_items[0]["namespace"], json!("team-a"));
    assert_eq!(updated_items[0]["name"], json!("research-task"));
    assert!(updated_items[0]["company_id"].as_str().is_some());
    assert_eq!(updated_items[0]["spec"], updated_task["spec"]);
    assert_eq!(
        updated_items[0]["annotations"],
        json!({ "hiveplane.dev/requested-by": "owner@sync.test" })
    );
    assert_eq!(
        updated_items[0]["desired_revision"],
        json!(updated_revision)
    );
    assert_eq!(updated_items[0]["deleted"], json!(false));

    report_sync(
        &app,
        &credentials,
        "AgentTask",
        "research-task",
        updated_revision,
        "failed",
        Some("kubernetes apply rejected"),
    )
    .await;

    let failed = json_body(get_task(&app, &cookie).await).await;
    assert_eq!(failed["sync_state"], json!("failed"));
    assert_eq!(
        failed["last_sync_error"],
        json!("kubernetes apply rejected")
    );

    report_sync(
        &app,
        &credentials,
        "AgentTask",
        "research-task",
        updated_revision,
        "applied",
        None,
    )
    .await;

    let recovered = json_body(get_task(&app, &cookie).await).await;
    assert_eq!(recovered["sync_state"], json!("applied"));
    assert_eq!(recovered["last_sync_error"], Value::Null);

    let deleted = delete_task(&app, &cookie).await;
    let deleted_revision = deleted["desired_revision"]
        .as_i64()
        .expect("deleted revision should exist");
    assert!(deleted_revision > updated_revision);

    let delete_sync = fetch_sync(&app, &credentials, updated_revision).await;
    assert_eq!(delete_sync["next_revision"], json!(deleted_revision));
    let delete_items = delete_sync["items"]
        .as_array()
        .expect("delete sync should include items");
    assert_eq!(delete_items.len(), 1);
    assert_eq!(delete_items[0]["kind"], json!("AgentTask"));
    assert_eq!(delete_items[0]["namespace"], json!("team-a"));
    assert_eq!(delete_items[0]["name"], json!("research-task"));
    assert!(delete_items[0]["company_id"].as_str().is_some());
    assert_eq!(delete_items[0]["spec"], deleted["spec"]);
    assert_eq!(delete_items[0]["desired_revision"], json!(deleted_revision));
    assert_eq!(delete_items[0]["deleted"], json!(true));

    let empty_sync = fetch_sync(&app, &credentials, deleted_revision).await;
    assert_eq!(empty_sync["next_revision"], json!(deleted_revision));
    assert_eq!(empty_sync["items"], json!([]));

    let owner_get_after_delete = get_task(&app, &cookie).await;
    assert_eq!(owner_get_after_delete.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn clusters_only_fetch_company_scoped_desired_state() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;

    let owner_a_cookie = sign_up_owner(&app, "sync-tenant-a", "owner@sync-tenant-a.test").await;
    let mut owner_a_credentials = issue_bootstrap_credentials(&app, &owner_a_cookie).await;
    register_cluster(&app, &mut owner_a_credentials).await;
    let owner_a_agent =
        create_agent(&app, &owner_a_cookie, "ghcr.io/hiveplane/tenant-a:1.0.0").await;

    let owner_b_cookie = sign_up_owner(&app, "sync-tenant-b", "owner@sync-tenant-b.test").await;
    let mut owner_b_credentials = issue_bootstrap_credentials(&app, &owner_b_cookie).await;
    register_cluster(&app, &mut owner_b_credentials).await;
    let owner_b_agent =
        create_agent(&app, &owner_b_cookie, "ghcr.io/hiveplane/tenant-b:2.0.0").await;

    let owner_a_sync = fetch_sync(&app, &owner_a_credentials, 0).await;
    let owner_a_items = owner_a_sync["items"]
        .as_array()
        .expect("owner A sync should include items");
    assert_eq!(owner_a_items.len(), 1);
    assert_eq!(owner_a_items[0]["kind"], json!("Agent"));
    assert_eq!(owner_a_items[0]["namespace"], json!("team-a"));
    assert_eq!(owner_a_items[0]["name"], json!("research-agent"));
    assert!(owner_a_items[0]["company_id"].as_str().is_some());
    assert_eq!(owner_a_items[0]["spec"], owner_a_agent["spec"]);
    assert_eq!(
        owner_a_items[0]["desired_revision"],
        owner_a_agent["desired_revision"]
    );
    assert_eq!(owner_a_items[0]["deleted"], json!(false));

    let owner_b_sync = fetch_sync(&app, &owner_b_credentials, 0).await;
    let owner_b_items = owner_b_sync["items"]
        .as_array()
        .expect("owner B sync should include items");
    assert_eq!(owner_b_items.len(), 1);
    assert_eq!(owner_b_items[0]["kind"], json!("Agent"));
    assert_eq!(owner_b_items[0]["namespace"], json!("team-a"));
    assert_eq!(owner_b_items[0]["name"], json!("research-agent"));
    assert!(owner_b_items[0]["company_id"].as_str().is_some());
    assert_ne!(
        owner_a_items[0]["company_id"],
        owner_b_items[0]["company_id"]
    );
    assert_eq!(owner_b_items[0]["spec"], owner_b_agent["spec"]);
    assert_eq!(
        owner_b_items[0]["desired_revision"],
        owner_b_agent["desired_revision"]
    );
    assert_eq!(owner_b_items[0]["deleted"], json!(false));
}
