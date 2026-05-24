use std::{path::PathBuf, sync::OnceLock};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use hiveplane_api::{Config, app::build_app, auth::session, db::postgres, state::AppState};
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
    )
    .await;
    assert_eq!(signup_response.status(), StatusCode::CREATED);

    session_cookie(&signup_response)
}

fn extract_archive_entries(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut files = std::collections::BTreeMap::new();

    for entry in archive.entries().expect("entries should iterate") {
        let mut entry = entry.expect("entry should read");
        let path = entry
            .path()
            .expect("archive path should be present")
            .to_string_lossy()
            .to_string();
        let mut contents = Vec::new();
        use std::io::Read;
        entry
            .read_to_end(&mut contents)
            .expect("entry contents should read");
        files.insert(path, contents);
    }

    files
}

#[tokio::test]
async fn bundle_contains_chart_and_values() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "bootstrap-company", "owner@bootstrap.test").await;

    let metadata_response = request_json(
        &app,
        Method::POST,
        "/v1/bootstrap/bundle",
        json!({}),
        Some(&cookie),
    )
    .await;
    assert_eq!(metadata_response.status(), StatusCode::OK);
    let metadata_body = json_body(metadata_response).await;
    assert_eq!(
        metadata_body["cluster_name"],
        json!("bootstrap-company-cluster")
    );
    assert_eq!(metadata_body["namespace"], json!("hiveplane"));
    assert_eq!(metadata_body["helm_release_name"], json!("hiveplane"));
    assert_eq!(metadata_body["chart_directory"], json!("hiveplane"));
    assert_eq!(
        metadata_body["values_file_name"],
        json!("values.generated.yaml")
    );
    assert_eq!(metadata_body["install_readme_name"], json!("README.md"));

    let download_response = request_empty(
        &app,
        Method::POST,
        "/v1/bootstrap/bundle/download",
        Some(&cookie),
    )
    .await;
    assert_eq!(download_response.status(), StatusCode::OK);
    assert_eq!(
        download_response.headers().get(header::CONTENT_TYPE),
        Some(&header::HeaderValue::from_static("application/gzip"))
    );
    let content_disposition = download_response
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .expect("attachment header should be present")
        .to_str()
        .expect("attachment header should be utf8")
        .to_string();
    assert!(content_disposition.contains(".tar.gz"));

    let archive_files = extract_archive_entries(&body_bytes(download_response).await);
    let bundle_root = archive_files
        .keys()
        .next()
        .expect("archive should contain files")
        .split('/')
        .next()
        .expect("bundle root should be present")
        .to_string();

    assert!(archive_files.contains_key(&format!("{bundle_root}/hiveplane/Chart.yaml")));
    assert!(archive_files.contains_key(&format!("{bundle_root}/hiveplane/values.yaml")));
    assert!(archive_files.contains_key(&format!(
        "{bundle_root}/hiveplane/templates/deployment.yaml"
    )));
    assert!(archive_files.contains_key(&format!("{bundle_root}/values.generated.yaml")));
    assert!(archive_files.contains_key(&format!("{bundle_root}/README.md")));

    let generated_values = archive_files
        .get(&format!("{bundle_root}/values.generated.yaml"))
        .expect("generated values should be present");
    let values_yaml: serde_yaml::Value =
        serde_yaml::from_slice(generated_values).expect("generated values should parse");

    assert_eq!(
        values_yaml["controlPlane"]["enabled"],
        serde_yaml::Value::Bool(true)
    );
    assert_eq!(
        values_yaml["controlPlane"]["apiBaseUrl"],
        serde_yaml::Value::String("https://api.example.test".to_string())
    );
    assert_eq!(
        values_yaml["install"]["namespace"],
        serde_yaml::Value::String("hiveplane".to_string())
    );
    assert_eq!(
        values_yaml["install"]["releaseName"],
        serde_yaml::Value::String("hiveplane".to_string())
    );
    assert_eq!(
        values_yaml["serviceAccount"]["name"],
        serde_yaml::Value::String("hiveplane-operator".to_string())
    );
    assert!(values_yaml["controlPlane"]["clusterId"].is_string());
    assert!(values_yaml["controlPlane"]["bootstrapCredential"].is_string());

    let readme = String::from_utf8(
        archive_files
            .get(&format!("{bundle_root}/README.md"))
            .expect("readme should be present")
            .clone(),
    )
    .expect("readme should be utf8");
    assert!(readme.contains("helm upgrade --install"));
    assert!(readme.contains("values.generated.yaml"));
    assert!(readme.contains("README.md"));
}

#[tokio::test]
async fn bundle_uses_editable_settings_for_downloads() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "bootstrap-company", "owner@bootstrap.test").await;

    let metadata_response = request_json(
        &app,
        Method::POST,
        "/v1/bootstrap/bundle",
        json!({
            "cluster_name": "bootstrap-company-tenant",
            "namespace": "tenant-a",
            "helm_release_name": "tenant-release"
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(metadata_response.status(), StatusCode::OK);
    let metadata_body = json_body(metadata_response).await;
    assert_eq!(
        metadata_body["cluster_name"],
        json!("bootstrap-company-tenant")
    );
    assert_eq!(metadata_body["namespace"], json!("tenant-a"));
    assert_eq!(metadata_body["helm_release_name"], json!("tenant-release"));

    let download_response = request_empty(
        &app,
        Method::POST,
        "/v1/bootstrap/bundle/download",
        Some(&cookie),
    )
    .await;
    assert_eq!(download_response.status(), StatusCode::OK);

    let archive_files = extract_archive_entries(&body_bytes(download_response).await);
    let bundle_root = archive_files
        .keys()
        .next()
        .expect("archive should contain files")
        .split('/')
        .next()
        .expect("bundle root should be present")
        .to_string();

    let generated_values = archive_files
        .get(&format!("{bundle_root}/values.generated.yaml"))
        .expect("generated values should be present");
    let values_yaml: serde_yaml::Value =
        serde_yaml::from_slice(generated_values).expect("generated values should parse");

    assert_eq!(
        values_yaml["controlPlane"]["enabled"],
        serde_yaml::Value::Bool(true)
    );
    assert_eq!(
        values_yaml["controlPlane"]["clusterName"],
        serde_yaml::Value::String("bootstrap-company-tenant".to_string())
    );
    assert_eq!(
        values_yaml["install"]["namespace"],
        serde_yaml::Value::String("tenant-a".to_string())
    );
    assert_eq!(
        values_yaml["install"]["releaseName"],
        serde_yaml::Value::String("tenant-release".to_string())
    );

    let readme = String::from_utf8(
        archive_files
            .get(&format!("{bundle_root}/README.md"))
            .expect("readme should be present")
            .clone(),
    )
    .expect("readme should be utf8");
    assert!(readme.contains("bootstrap-company-tenant"));
    assert!(readme.contains("tenant-a"));
    assert!(readme.contains("tenant-release"));
}

#[tokio::test]
async fn bundle_download_rejects_get_requests() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "bootstrap-company", "owner@bootstrap.test").await;

    let response = request_empty(
        &app,
        Method::GET,
        "/v1/bootstrap/bundle/download",
        Some(&cookie),
    )
    .await;

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn render_managed_resource_yaml() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "manifest-company", "owner@manifest.test").await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/manifests/render",
        json!({
            "kind": "Agent",
            "name": "research-agent",
            "namespace": "tenant-a",
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:1.0.0",
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-4o-mini"
                    }
                },
                "scaling": {
                    "minReplicas": 1,
                    "maxReplicas": 3,
                    "metrics": [
                        {
                            "type": "QueueDepth",
                            "target": "5"
                        }
                    ]
                },
                "budget": {
                    "maxTokensPerHour": 1000,
                    "maxCostPerDay": 25.0,
                    "action": "pause",
                    "allowedModels": ["gpt-4o-mini"]
                }
            }
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let rendered_yaml = body["yaml"]
        .as_str()
        .expect("yaml response should be a string");
    let parsed: serde_yaml::Value =
        serde_yaml::from_str(rendered_yaml).expect("rendered yaml should parse");

    assert_eq!(body["kind"], json!("Agent"));
    assert_eq!(body["name"], json!("research-agent"));
    assert_eq!(
        parsed["apiVersion"],
        serde_yaml::Value::String("hiveplane.dev/v1alpha1".into())
    );
    assert_eq!(parsed["kind"], serde_yaml::Value::String("Agent".into()));
    assert_eq!(
        parsed["metadata"]["namespace"],
        serde_yaml::Value::String("tenant-a".into())
    );
    assert_eq!(
        parsed["spec"]["template"]["image"],
        serde_yaml::Value::String("ghcr.io/hiveplane/research-agent:1.0.0".into())
    );
    assert_eq!(
        parsed["spec"]["budget"]["allowedModels"][0],
        serde_yaml::Value::String("gpt-4o-mini".into())
    );
}

#[tokio::test]
async fn render_agent_task_yaml_includes_requestor_annotation() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "manifest-task-company", "owner@manifest-task.test").await;

    let response = request_json(
        &app,
        Method::POST,
        "/v1/manifests/render",
        json!({
            "kind": "AgentTask",
            "name": "research-task",
            "namespace": "tenant-a",
            "spec": {
                "agentRef": "research-agent",
                "input": { "prompt": "Summarize this." },
                "timeout": "10m",
                "retries": 1
            }
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let rendered_yaml = body["yaml"]
        .as_str()
        .expect("yaml response should be a string");
    let parsed: serde_yaml::Value =
        serde_yaml::from_str(rendered_yaml).expect("rendered yaml should parse");

    assert_eq!(
        parsed["metadata"]["annotations"]["hiveplane.dev/requested-by"],
        serde_yaml::Value::String("owner@manifest-task.test".into())
    );
}
