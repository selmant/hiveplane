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
            "password": "correct-password"
        }),
        None,
    )
    .await;
    assert_eq!(signup_response.status(), StatusCode::CREATED);

    session_cookie(&signup_response)
}

fn agent_spec(image: &str) -> Value {
    json!({
        "template": {
            "image": image,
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
    })
}

fn task_spec(agent: &str, prompt: &str) -> Value {
    json!({
        "agentRef": agent,
        "input": {
            "prompt": prompt,
            "configMapRef": "task-context"
        },
        "timeout": "10m",
        "retries": 2
    })
}

fn assert_validation_field(body: &Value, error: &str, field: &str) {
    assert_eq!(body["error"], json!(error));
    assert!(
        body["validation_errors"]
            .as_array()
            .expect("validation errors should be an array")
            .iter()
            .any(|detail| detail["field"] == field),
        "expected validation field `{field}` in {body}"
    );
}

#[tokio::test]
async fn owner_can_crud_agents_and_tasks() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "crud-owner", "owner@crud.test").await;

    let create_agent = request_json(
        &app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "team-a",
            "name": "research-agent",
            "spec": agent_spec("ghcr.io/hiveplane/research-agent:1.0.0")
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(create_agent.status(), StatusCode::CREATED);
    let created_agent = json_body(create_agent).await;
    let created_agent_revision = created_agent["desired_revision"]
        .as_i64()
        .expect("agent revision should exist");
    assert_eq!(created_agent["kind"], json!("Agent"));
    assert_eq!(
        created_agent["spec"]["template"]["image"],
        json!("ghcr.io/hiveplane/research-agent:1.0.0")
    );
    assert_eq!(created_agent["sync_state"], json!("pending"));

    let create_task = request_json(
        &app,
        Method::POST,
        "/v1/agent-tasks",
        json!({
            "namespace": "team-a",
            "name": "summarize-release",
            "spec": task_spec("research-agent", "Summarize the latest release notes.")
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(create_task.status(), StatusCode::CREATED);
    let created_task = json_body(create_task).await;
    let created_task_revision = created_task["desired_revision"]
        .as_i64()
        .expect("task revision should exist");
    assert!(created_task_revision > created_agent_revision);
    assert_eq!(created_task["kind"], json!("AgentTask"));
    assert_eq!(created_task["spec"]["agentRef"], json!("research-agent"));
    assert_eq!(
        created_task["spec"]["input"]["prompt"],
        json!("Summarize the latest release notes.")
    );

    let list_agents = request_empty(&app, Method::GET, "/v1/agents", Some(&cookie)).await;
    assert_eq!(list_agents.status(), StatusCode::OK);
    assert_eq!(
        json_body(list_agents).await["items"],
        json!([created_agent.clone()])
    );

    let list_tasks = request_empty(&app, Method::GET, "/v1/agent-tasks", Some(&cookie)).await;
    assert_eq!(list_tasks.status(), StatusCode::OK);
    assert_eq!(
        json_body(list_tasks).await["items"],
        json!([created_task.clone()])
    );

    let update_agent = request_json(
        &app,
        Method::PUT,
        "/v1/agents/team-a/research-agent",
        json!({
            "spec": {
                "template": {
                    "image": "ghcr.io/hiveplane/research-agent:2.0.0",
                    "runtime": "python",
                    "model": {
                        "provider": "openai",
                        "name": "gpt-4.1"
                    }
                },
                "budget": {
                    "maxTokensPerHour": 2500,
                    "maxCostPerDay": 40.0,
                    "action": "throttle",
                    "allowedModels": ["gpt-4.1", "gpt-4o-mini"]
                }
            }
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(update_agent.status(), StatusCode::OK);
    let updated_agent = json_body(update_agent).await;
    assert!(
        updated_agent["desired_revision"]
            .as_i64()
            .expect("updated agent revision should exist")
            > created_agent_revision
    );
    assert_eq!(
        updated_agent["spec"]["template"]["image"],
        json!("ghcr.io/hiveplane/research-agent:2.0.0")
    );
    assert_eq!(updated_agent["spec"]["budget"]["action"], json!("throttle"));

    let update_task = request_json(
        &app,
        Method::PUT,
        "/v1/agent-tasks/team-a/summarize-release",
        json!({
            "spec": {
                "agentRef": "research-agent",
                "input": {
                    "prompt": "Summarize and categorize the latest release notes.",
                    "configMapRef": "updated-context"
                },
                "timeout": "30m",
                "retries": 4
            }
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(update_task.status(), StatusCode::OK);
    let updated_task = json_body(update_task).await;
    assert_eq!(
        updated_task["spec"]["input"]["prompt"],
        json!("Summarize and categorize the latest release notes.")
    );
    assert_eq!(updated_task["spec"]["retries"], json!(4));

    let delete_task = request_empty(
        &app,
        Method::DELETE,
        "/v1/agent-tasks/team-a/summarize-release",
        Some(&cookie),
    )
    .await;
    assert_eq!(delete_task.status(), StatusCode::OK);
    let deleted_task = json_body(delete_task).await;
    assert!(deleted_task["deleted_at"].as_str().is_some());
    assert_eq!(deleted_task["sync_state"], json!("pending"));

    let delete_agent = request_empty(
        &app,
        Method::DELETE,
        "/v1/agents/team-a/research-agent",
        Some(&cookie),
    )
    .await;
    assert_eq!(delete_agent.status(), StatusCode::OK);
    let deleted_agent = json_body(delete_agent).await;
    assert!(deleted_agent["deleted_at"].as_str().is_some());
    assert_eq!(deleted_agent["sync_state"], json!("pending"));

    let get_deleted_task = request_empty(
        &app,
        Method::GET,
        "/v1/agent-tasks/team-a/summarize-release",
        Some(&cookie),
    )
    .await;
    assert_eq!(get_deleted_task.status(), StatusCode::NOT_FOUND);

    let get_deleted_agent = request_empty(
        &app,
        Method::GET,
        "/v1/agents/team-a/research-agent",
        Some(&cookie),
    )
    .await;
    assert_eq!(get_deleted_agent.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn resource_validation_enforces_agent_template_and_task_reference_rules() {
    let _guard = docker_test_lock().lock().await;
    let harness = support::PostgresTestHarness::start()
        .await
        .expect("postgres harness should start");
    let app = build_test_app(harness.database_url).await;
    let cookie = sign_up_owner(&app, "crud-validation", "owner@crud-validation.test").await;

    let invalid_agent = request_json(
        &app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "team-a",
            "name": "invalid-agent",
            "spec": {
                "template": {
                    "image": "   ",
                    "runtime": "python"
                }
            }
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(invalid_agent.status(), StatusCode::BAD_REQUEST);
    let invalid_agent_body = json_body(invalid_agent).await;
    assert_validation_field(
        &invalid_agent_body,
        "invalid Agent spec",
        "spec.template.image",
    );

    let missing_agent_task = request_json(
        &app,
        Method::POST,
        "/v1/agent-tasks",
        json!({
            "namespace": "team-a",
            "name": "missing-agent-task",
            "spec": task_spec("missing-agent", "Run something useful.")
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(missing_agent_task.status(), StatusCode::BAD_REQUEST);
    let missing_agent_task_body = json_body(missing_agent_task).await;
    assert_validation_field(
        &missing_agent_task_body,
        "invalid AgentTask spec",
        "spec.agentRef",
    );

    let ready_agent = request_json(
        &app,
        Method::POST,
        "/v1/agents",
        json!({
            "namespace": "team-a",
            "name": "ready-agent",
            "spec": agent_spec("ghcr.io/hiveplane/research-agent:1.0.0")
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(ready_agent.status(), StatusCode::CREATED);

    let invalid_task = request_json(
        &app,
        Method::POST,
        "/v1/agent-tasks",
        json!({
            "namespace": "team-a",
            "name": "blank-task",
            "spec": task_spec("ready-agent", "   ")
        }),
        Some(&cookie),
    )
    .await;
    assert_eq!(invalid_task.status(), StatusCode::BAD_REQUEST);
    let invalid_task_body = json_body(invalid_task).await;
    assert_validation_field(
        &invalid_task_body,
        "invalid AgentTask spec",
        "spec.input.prompt",
    );
}
