use hiveplane_grpc::agent_stream_v1::{
    Handshake, SidecarMessage, agent_stream_service_client::AgentStreamServiceClient,
    sidecar_message::Payload as SP,
};
use tokio_stream::wrappers::ReceiverStream;

async fn spawn_ctrl() -> (
    String,
    String,
    std::sync::Arc<hiveplane_ctrl::agent_store::AgentStore>,
    std::sync::Arc<hiveplane_ctrl::budget::BudgetLedger>,
) {
    spawn_ctrl_with_token(None).await
}

async fn spawn_ctrl_with_token(
    shared_token: Option<&str>,
) -> (
    String,
    String,
    std::sync::Arc<hiveplane_ctrl::agent_store::AgentStore>,
    std::sync::Arc<hiveplane_ctrl::budget::BudgetLedger>,
) {
    let grpc_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_addr = grpc_listener.local_addr().unwrap();
    let http_addr = http_listener.local_addr().unwrap();

    let store = hiveplane_ctrl::agent_store::AgentStore::new();
    let ledger = hiveplane_ctrl::budget::BudgetLedger::new();

    let store_clone = std::sync::Arc::clone(&store);
    let ledger_clone = std::sync::Arc::clone(&ledger);

    tokio::spawn(hiveplane_ctrl::serve_with_auth(
        grpc_listener,
        http_listener,
        std::sync::Arc::clone(&store),
        std::sync::Arc::clone(&ledger),
        shared_token.map(str::to_string),
    ));

    // Give server a moment to bind
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    (
        format!("http://{grpc_addr}"),
        format!("http://{http_addr}"),
        store_clone,
        ledger_clone,
    )
}

#[tokio::test]
async fn ctrl_http_rejects_missing_shared_token_when_configured() {
    let (_grpc_url, http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ctrl_http_rejects_missing_shared_token_before_parsing_body() {
    let (_grpc_url, http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .header("content-type", "application/json")
        .body("{")
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ctrl_http_rejects_wrong_shared_token_when_configured() {
    let (_grpc_url, http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .bearer_auth("wrong-token")
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ctrl_http_accepts_matching_shared_token_when_configured() {
    let (_grpc_url, http_url, store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .bearer_auth("secret-token")
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        store
            .get("agent-z")
            .await
            .expect("config should be stored")
            .max_tokens_per_hour,
        Some(5000)
    );
}

#[tokio::test]
async fn ctrl_grpc_rejects_missing_shared_token_when_configured() {
    let (grpc_url, _http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let channel = tonic::transport::Channel::from_shared(grpc_url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut grpc_client = AgentStreamServiceClient::new(channel);

    let (_tx, rx) = tokio::sync::mpsc::channel::<SidecarMessage>(4);
    let result = grpc_client.stream(ReceiverStream::new(rx)).await;

    assert!(result.is_err());
    assert_eq!(result.unwrap_err().code(), tonic::Code::Unauthenticated);
}

#[tokio::test]
async fn ctrl_grpc_rejects_wrong_shared_token_when_configured() {
    let (grpc_url, _http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let channel = tonic::transport::Channel::from_shared(grpc_url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut grpc_client =
        AgentStreamServiceClient::with_interceptor(channel, |mut req: tonic::Request<()>| {
            req.metadata_mut().insert(
                "authorization",
                "Bearer wrong-token".parse().expect("valid metadata value"),
            );
            Ok(req)
        });

    let (_tx, rx) = tokio::sync::mpsc::channel::<SidecarMessage>(4);
    let result = grpc_client.stream(ReceiverStream::new(rx)).await;

    assert!(result.is_err());
    assert_eq!(result.unwrap_err().code(), tonic::Code::Unauthenticated);
}

#[tokio::test]
async fn ctrl_grpc_accepts_matching_shared_token_when_configured() {
    let (grpc_url, http_url, _store, _ledger) = spawn_ctrl_with_token(Some("secret-token")).await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .bearer_auth("secret-token")
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);

    let channel = tonic::transport::Channel::from_shared(grpc_url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut grpc_client =
        AgentStreamServiceClient::with_interceptor(channel, |mut req: tonic::Request<()>| {
            req.metadata_mut().insert(
                "authorization",
                "Bearer secret-token".parse().expect("valid metadata value"),
            );
            Ok(req)
        });

    let (tx, rx) = tokio::sync::mpsc::channel(4);
    tx.send(SidecarMessage {
        payload: Some(SP::Handshake(Handshake {
            agent_id: "agent-z".into(),
            namespace: "default".into(),
            task_id: "".into(),
        })),
    })
    .await
    .unwrap();
    drop(tx);

    let mut stream = grpc_client
        .stream(ReceiverStream::new(rx))
        .await
        .unwrap()
        .into_inner();

    let msg = stream
        .message()
        .await
        .unwrap()
        .expect("initial enforcement state");
    let state = match msg.payload.unwrap() {
        hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
        other => panic!("unexpected payload: {other:?}"),
    };
    assert_eq!(state.budget_remaining_tokens, 5000);
}

#[tokio::test]
async fn ctrl_grpc_rejects_duplicate_active_agent_stream() {
    let (grpc_url, http_url, _store, _ledger) = spawn_ctrl().await;

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-a/config"))
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);

    let channel = tonic::transport::Channel::from_shared(grpc_url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut first_client = AgentStreamServiceClient::new(channel.clone());
    let mut second_client = AgentStreamServiceClient::new(channel);

    let (first_tx, first_rx) = tokio::sync::mpsc::channel(4);
    first_tx
        .send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-1".into(),
            })),
        })
        .await
        .unwrap();

    let mut first_stream = first_client
        .stream(ReceiverStream::new(first_rx))
        .await
        .unwrap()
        .into_inner();
    first_stream
        .message()
        .await
        .unwrap()
        .expect("first stream should receive initial enforcement state");

    let (second_tx, second_rx) = tokio::sync::mpsc::channel(4);
    second_tx
        .send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-2".into(),
            })),
        })
        .await
        .unwrap();
    drop(second_tx);

    let mut second_stream = second_client
        .stream(ReceiverStream::new(second_rx))
        .await
        .unwrap()
        .into_inner();
    let err = second_stream
        .message()
        .await
        .expect_err("duplicate active stream should fail");
    assert_eq!(err.code(), tonic::Code::AlreadyExists);

    drop(first_tx);
}

#[tokio::test]
async fn operator_push_then_stream_receives_enforcement_state() {
    let (grpc_url, http_url, _store, _ledger) = spawn_ctrl().await;

    // 1. Operator pushes config via HTTP
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{http_url}/internal/agents/agent-z/config"))
        .bearer_auth("secret-token")
        .json(&serde_json::json!({
            "budget": {"max_tokens_per_hour": 5000},
            "fail_mode": "open"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);

    // 2. Sidecar connects and should receive EnforcementState
    let channel = tonic::transport::Channel::from_shared(grpc_url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut grpc_client =
        AgentStreamServiceClient::with_interceptor(channel, |mut req: tonic::Request<()>| {
            req.metadata_mut().insert(
                "authorization",
                "Bearer secret-token".parse().expect("valid metadata value"),
            );
            Ok(req)
        });

    let (tx, rx) = tokio::sync::mpsc::channel(4);
    tx.send(SidecarMessage {
        payload: Some(SP::Handshake(Handshake {
            agent_id: "agent-z".into(),
            namespace: "default".into(),
            task_id: "".into(),
        })),
    })
    .await
    .unwrap();
    drop(tx);

    let mut stream = grpc_client
        .stream(ReceiverStream::new(rx))
        .await
        .unwrap()
        .into_inner();

    let msg = stream
        .message()
        .await
        .unwrap()
        .expect("initial enforcement state");
    let state = match msg.payload.unwrap() {
        hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
        other => panic!("unexpected payload: {other:?}"),
    };
    assert!(state.allow_traffic);
    assert_eq!(state.budget_remaining_tokens, 5000);
    assert_eq!(state.fail_mode, "open");
}
