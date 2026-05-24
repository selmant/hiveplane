use std::collections::HashSet;
use std::pin::Pin;
use std::sync::Arc;

use futures::{Stream, StreamExt};
use hiveplane_grpc::agent_stream_v1::{
    Ack, CtrlMessage, EnforcementState, SafetyConfig as ProtoSafetyConfig, SidecarMessage,
    agent_stream_service_server::AgentStreamService, ctrl_message::Payload as CtrlPayload,
    sidecar_message::Payload as SidecarPayload,
};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status, Streaming};

use crate::agent_store::{AgentConfig, AgentStore};
use crate::auth::SharedToken;
use crate::budget::BudgetLedger;
use crate::workload_identity::{
    WORKLOAD_TOKEN_METADATA_KEY, WorkloadIdentityError, WorkloadIdentityVerifier,
};

pub struct AgentStreamServiceImpl {
    pub store: Arc<AgentStore>,
    pub ledger: Arc<BudgetLedger>,
    pub shared_token: Option<SharedToken>,
    pub workload_identity_verifier: Option<Arc<dyn WorkloadIdentityVerifier>>,
    pub active_streams: Arc<ActiveAgentStreamRegistry>,
}

impl AgentStreamServiceImpl {
    pub fn new(
        store: Arc<AgentStore>,
        ledger: Arc<BudgetLedger>,
        shared_token: Option<SharedToken>,
        workload_identity_verifier: Option<Arc<dyn WorkloadIdentityVerifier>>,
    ) -> Self {
        Self {
            store,
            ledger,
            shared_token,
            workload_identity_verifier,
            active_streams: Arc::new(ActiveAgentStreamRegistry::default()),
        }
    }
}

#[derive(Default)]
pub struct ActiveAgentStreamRegistry {
    active_agent_ids: std::sync::Mutex<HashSet<String>>,
}

impl ActiveAgentStreamRegistry {
    fn try_acquire(self: &Arc<Self>, agent_id: &str) -> Option<ActiveAgentStreamLease> {
        let mut active_agent_ids = self
            .active_agent_ids
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if active_agent_ids.insert(agent_id.to_string()) {
            Some(ActiveAgentStreamLease {
                registry: Arc::clone(self),
                agent_id: agent_id.to_string(),
            })
        } else {
            None
        }
    }
}

struct ActiveAgentStreamLease {
    registry: Arc<ActiveAgentStreamRegistry>,
    agent_id: String,
}

impl Drop for ActiveAgentStreamLease {
    fn drop(&mut self) {
        let mut active_agent_ids = self
            .registry
            .active_agent_ids
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        active_agent_ids.remove(&self.agent_id);
    }
}

#[tonic::async_trait]
impl AgentStreamService for AgentStreamServiceImpl {
    type StreamStream = Pin<Box<dyn Stream<Item = Result<CtrlMessage, Status>> + Send + 'static>>;

    async fn stream(
        &self,
        request: Request<Streaming<SidecarMessage>>,
    ) -> Result<Response<Self::StreamStream>, Status> {
        if let Some(shared_token) = &self.shared_token {
            if !shared_token.validate_grpc_metadata(request.metadata()) {
                tracing::warn!("ctrl: rejected unauthenticated agent stream");
                return Err(Status::unauthenticated("authentication required"));
            }
        }

        let workload_token = if self.workload_identity_verifier.is_some() {
            Some(
                request
                    .metadata()
                    .get(WORKLOAD_TOKEN_METADATA_KEY)
                    .and_then(|value| value.to_str().ok())
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| {
                        tracing::warn!("ctrl: rejected agent stream without workload token");
                        Status::unauthenticated("workload identity token required")
                    })?
                    .to_string(),
            )
        } else {
            None
        };

        let inbound = request.into_inner();
        let (tx, rx) = mpsc::channel::<Result<CtrlMessage, Status>>(16);

        let store = Arc::clone(&self.store);
        let ledger = Arc::clone(&self.ledger);
        let active_streams = Arc::clone(&self.active_streams);
        let workload_identity_verifier = self.workload_identity_verifier.clone();

        tokio::spawn(async move {
            handle_stream(
                inbound,
                tx,
                store,
                ledger,
                active_streams,
                workload_token,
                workload_identity_verifier,
            )
            .await;
        });

        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }
}

async fn handle_stream(
    mut inbound: Streaming<SidecarMessage>,
    tx: mpsc::Sender<Result<CtrlMessage, Status>>,
    store: Arc<AgentStore>,
    ledger: Arc<BudgetLedger>,
    active_streams: Arc<ActiveAgentStreamRegistry>,
    workload_token: Option<String>,
    workload_identity_verifier: Option<Arc<dyn WorkloadIdentityVerifier>>,
) {
    let mut agent_id: Option<String> = None;
    let mut active_stream_lease: Option<ActiveAgentStreamLease> = None;
    let mut config_rx: Option<tokio::sync::broadcast::Receiver<Arc<AgentConfig>>> = None;

    loop {
        // Check for pending config broadcast (non-blocking)
        if let Some(rx) = config_rx.as_mut() {
            match rx.try_recv() {
                Ok(cfg) => {
                    let id = agent_id.as_deref().unwrap_or("");
                    let (rem_tokens, rem_cost) = ledger
                        .remaining(
                            id,
                            cfg.max_tokens_per_hour,
                            cfg.max_cost_per_day_microdollars,
                        )
                        .await;
                    let state = build_enforcement_state(&cfg, rem_tokens, rem_cost);
                    if tx
                        .send(Ok(CtrlMessage {
                            payload: Some(CtrlPayload::State(state)),
                        }))
                        .await
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                Err(tokio::sync::broadcast::error::TryRecvError::Empty) => {}
                Err(_) => {}
            }
        }

        // Wait for next inbound message
        let msg = match inbound.next().await {
            None | Some(Err(_)) => break,
            Some(Ok(m)) => m,
        };

        match msg.payload {
            Some(SidecarPayload::Handshake(h)) => {
                tracing::info!(agent_id = %h.agent_id, ns = %h.namespace, "ctrl: stream handshake");
                if agent_id.is_some() {
                    tracing::warn!("ctrl: rejected repeated handshake on active stream");
                    let _ = tx
                        .send(Err(Status::failed_precondition(
                            "stream handshake already completed",
                        )))
                        .await;
                    break;
                }
                if let (Some(verifier), Some(token)) =
                    (&workload_identity_verifier, workload_token.as_deref())
                {
                    if let Err(err) = verifier.verify(token, &h.namespace, &h.agent_id).await {
                        tracing::warn!(agent_id = %h.agent_id, ns = %h.namespace, error = %err, "ctrl: rejected mismatched workload identity");
                        let status = match err {
                            WorkloadIdentityError::Unauthenticated
                            | WorkloadIdentityError::AudienceMismatch => {
                                Status::unauthenticated("workload identity rejected")
                            }
                            WorkloadIdentityError::IdentityMismatch { .. } => {
                                Status::permission_denied("workload identity mismatch")
                            }
                            WorkloadIdentityError::ReviewFailed(_) => {
                                Status::unavailable("workload identity verification unavailable")
                            }
                        };
                        let _ = tx.send(Err(status)).await;
                        break;
                    }
                }
                let Some(lease) = active_streams.try_acquire(&h.agent_id) else {
                    tracing::warn!(
                        agent_id = %h.agent_id,
                        "ctrl: rejected duplicate active agent stream"
                    );
                    let _ = tx
                        .send(Err(Status::already_exists("agent stream already active")))
                        .await;
                    break;
                };
                agent_id = Some(h.agent_id.clone());
                active_stream_lease = Some(lease);
                config_rx = Some(store.subscribe(&h.agent_id).await);

                let cfg = store
                    .get(&h.agent_id)
                    .await
                    .unwrap_or_else(|| Arc::new(AgentConfig::default()));
                let (rem_tokens, rem_cost) = ledger
                    .remaining(
                        &h.agent_id,
                        cfg.max_tokens_per_hour,
                        cfg.max_cost_per_day_microdollars,
                    )
                    .await;
                let state = build_enforcement_state(&cfg, rem_tokens, rem_cost);
                if tx
                    .send(Ok(CtrlMessage {
                        payload: Some(CtrlPayload::State(state)),
                    }))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Some(SidecarPayload::Metering(event)) => {
                let id = match &agent_id {
                    Some(id) => id.clone(),
                    None => continue,
                };
                let tokens = (event.prompt_tokens + event.output_tokens) as u64;
                ledger
                    .record(&id, tokens, event.cost_microdollars.max(0) as u64)
                    .await;

                let cfg = store
                    .get(&id)
                    .await
                    .unwrap_or_else(|| Arc::new(AgentConfig::default()));
                let (rem_tokens, rem_cost) = ledger
                    .remaining(
                        &id,
                        cfg.max_tokens_per_hour,
                        cfg.max_cost_per_day_microdollars,
                    )
                    .await;
                let state = build_enforcement_state(&cfg, rem_tokens, rem_cost);
                if tx
                    .send(Ok(CtrlMessage {
                        payload: Some(CtrlPayload::State(state)),
                    }))
                    .await
                    .is_err()
                {
                    break;
                }
                let _ = tx
                    .send(Ok(CtrlMessage {
                        payload: Some(CtrlPayload::Ack(Ack {
                            event_timestamp_ms: event.timestamp_ms,
                        })),
                    }))
                    .await;
            }
            Some(SidecarPayload::Snapshot(snapshot)) => {
                let id = match &agent_id {
                    Some(id) => id.clone(),
                    None => {
                        tracing::debug!("ctrl: ignored usage snapshot before handshake");
                        continue;
                    }
                };
                let tokens = snapshot.total_tokens_this_hour.max(0) as u64;
                let cost = snapshot.total_cost_microdollars_today.max(0) as u64;
                ledger.ingest_snapshot(&id, tokens, cost).await;

                let cfg = store
                    .get(&id)
                    .await
                    .unwrap_or_else(|| Arc::new(AgentConfig::default()));
                let (rem_tokens, rem_cost) = ledger
                    .remaining(
                        &id,
                        cfg.max_tokens_per_hour,
                        cfg.max_cost_per_day_microdollars,
                    )
                    .await;
                let state = build_enforcement_state(&cfg, rem_tokens, rem_cost);
                if tx
                    .send(Ok(CtrlMessage {
                        payload: Some(CtrlPayload::State(state)),
                    }))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            None => {}
        }
    }

    if let Some(id) = &agent_id {
        tracing::info!(agent_id = %id, "ctrl: stream closed");
    }
    drop(active_stream_lease);
}

fn build_enforcement_state(
    cfg: &AgentConfig,
    remaining_tokens: i64,
    remaining_cost_microdollars: i64,
) -> EnforcementState {
    let allow_traffic = remaining_tokens > 0 && remaining_cost_microdollars > 0;
    EnforcementState {
        allow_traffic,
        budget_remaining_tokens: remaining_tokens,
        budget_remaining_cost_microdollars: remaining_cost_microdollars,
        allowed_models: cfg.allowed_models.clone(),
        fail_mode: cfg.fail_mode.clone(),
        safety: Some(ProtoSafetyConfig {
            redaction_mode: cfg.safety_mode.clone(),
            injection_mode: cfg.safety_mode.clone(),
            allowed_paths: vec![],
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_store::AgentConfig;
    use crate::workload_identity::WorkloadIdentityVerifier;
    use async_trait::async_trait;
    use hiveplane_grpc::agent_stream_v1::{
        Handshake, MeteringEvent, SidecarMessage, UsageSnapshot,
        agent_stream_service_client::AgentStreamServiceClient,
        agent_stream_service_server::AgentStreamServiceServer, sidecar_message::Payload as SP,
    };
    use tokio_stream::wrappers::ReceiverStream;
    use tonic::transport::{Channel, Server};

    struct FakeWorkloadIdentityVerifier {
        result: Result<(), WorkloadIdentityError>,
    }

    #[async_trait]
    impl WorkloadIdentityVerifier for FakeWorkloadIdentityVerifier {
        async fn verify(
            &self,
            _token: &str,
            _namespace: &str,
            _agent_id: &str,
        ) -> Result<(), WorkloadIdentityError> {
            match &self.result {
                Ok(()) => Ok(()),
                Err(WorkloadIdentityError::Unauthenticated) => {
                    Err(WorkloadIdentityError::Unauthenticated)
                }
                Err(WorkloadIdentityError::AudienceMismatch) => {
                    Err(WorkloadIdentityError::AudienceMismatch)
                }
                Err(WorkloadIdentityError::IdentityMismatch { expected, actual }) => {
                    Err(WorkloadIdentityError::IdentityMismatch {
                        expected: expected.clone(),
                        actual: actual.clone(),
                    })
                }
                Err(WorkloadIdentityError::ReviewFailed(message)) => {
                    Err(WorkloadIdentityError::ReviewFailed(message.clone()))
                }
            }
        }
    }

    async fn spawn_test_server() -> (
        AgentStreamServiceClient<Channel>,
        Arc<crate::agent_store::AgentStore>,
        Arc<crate::budget::BudgetLedger>,
    ) {
        let store = crate::agent_store::AgentStore::new();
        let ledger = crate::budget::BudgetLedger::new();
        let svc = AgentStreamServiceImpl::new(Arc::clone(&store), Arc::clone(&ledger), None, None);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let local_addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            Server::builder()
                .add_service(AgentStreamServiceServer::new(svc))
                .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                .await
                .unwrap();
        });
        let channel = Channel::from_shared(format!("http://{local_addr}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        (AgentStreamServiceClient::new(channel), store, ledger)
    }

    async fn spawn_test_server_with_identity(
        verifier: Arc<dyn WorkloadIdentityVerifier>,
    ) -> (
        AgentStreamServiceClient<Channel>,
        Arc<crate::agent_store::AgentStore>,
        Arc<crate::budget::BudgetLedger>,
    ) {
        let store = crate::agent_store::AgentStore::new();
        let ledger = crate::budget::BudgetLedger::new();
        let svc = AgentStreamServiceImpl::new(
            Arc::clone(&store),
            Arc::clone(&ledger),
            None,
            Some(verifier),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let local_addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            Server::builder()
                .add_service(AgentStreamServiceServer::new(svc))
                .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                .await
                .unwrap();
        });
        let channel = Channel::from_shared(format!("http://{local_addr}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        (AgentStreamServiceClient::new(channel), store, ledger)
    }

    fn stream_request(
        rx: tokio::sync::mpsc::Receiver<SidecarMessage>,
        workload_token: Option<&str>,
    ) -> tonic::Request<ReceiverStream<SidecarMessage>> {
        let mut request = tonic::Request::new(ReceiverStream::new(rx));
        if let Some(workload_token) = workload_token {
            request.metadata_mut().insert(
                WORKLOAD_TOKEN_METADATA_KEY,
                workload_token.parse().expect("valid metadata value"),
            );
        }
        request
    }

    #[tokio::test]
    async fn handshake_triggers_enforcement_state_push() {
        let (mut client, store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        store
            .upsert(
                "agent-a",
                AgentConfig {
                    max_tokens_per_hour: Some(10_000),
                    fail_mode: "open".into(),
                    ..Default::default()
                },
            )
            .await;

        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-1".into(),
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(ReceiverStream::new(rx))
            .await
            .unwrap()
            .into_inner();

        let msg = stream
            .message()
            .await
            .unwrap()
            .expect("should receive EnforcementState");
        let enforcement_state = match msg.payload.expect("payload") {
            hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
            other => panic!("unexpected: {other:?}"),
        };
        assert!(enforcement_state.allow_traffic);
        assert_eq!(enforcement_state.budget_remaining_tokens, 10_000);
        assert_eq!(enforcement_state.fail_mode, "open");
    }

    #[tokio::test]
    async fn workload_identity_matching_handshake_is_accepted() {
        let verifier = Arc::new(FakeWorkloadIdentityVerifier { result: Ok(()) });
        let (mut client, _store, _ledger) = spawn_test_server_with_identity(verifier).await;
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-1".into(),
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(stream_request(rx, Some("workload-token")))
            .await
            .unwrap()
            .into_inner();

        assert!(stream.message().await.unwrap().is_some());
    }

    #[tokio::test]
    async fn workload_identity_missing_token_is_rejected_before_stream_acceptance() {
        let verifier = Arc::new(FakeWorkloadIdentityVerifier { result: Ok(()) });
        let (mut client, _store, _ledger) = spawn_test_server_with_identity(verifier).await;
        let (_tx, rx) = tokio::sync::mpsc::channel(8);

        let err = client
            .stream(stream_request(rx, None))
            .await
            .expect_err("missing workload token should fail");

        assert_eq!(err.code(), tonic::Code::Unauthenticated);
    }

    #[tokio::test]
    async fn workload_identity_mismatch_rejects_handshake() {
        let verifier = Arc::new(FakeWorkloadIdentityVerifier {
            result: Err(WorkloadIdentityError::IdentityMismatch {
                expected: "system:serviceaccount:default:hiveplane-agent-agent-a".into(),
                actual: "system:serviceaccount:default:hiveplane-agent-agent-b".into(),
            }),
        });
        let (mut client, _store, _ledger) = spawn_test_server_with_identity(verifier).await;
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-1".into(),
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(stream_request(rx, Some("workload-token")))
            .await
            .unwrap()
            .into_inner();

        let err = stream
            .message()
            .await
            .expect_err("mismatched workload identity should fail");
        assert_eq!(err.code(), tonic::Code::PermissionDenied);
    }

    #[tokio::test]
    async fn duplicate_active_agent_stream_is_rejected() {
        let (mut client, store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        store
            .upsert(
                "agent-a",
                AgentConfig {
                    max_tokens_per_hour: Some(10_000),
                    fail_mode: "open".into(),
                    ..Default::default()
                },
            )
            .await;

        let (first_tx, first_rx) = tokio::sync::mpsc::channel(8);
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

        let mut first_stream = client
            .stream(ReceiverStream::new(first_rx))
            .await
            .unwrap()
            .into_inner();
        first_stream
            .message()
            .await
            .unwrap()
            .expect("first stream should receive initial state");

        let (second_tx, second_rx) = tokio::sync::mpsc::channel(8);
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

        let mut second_stream = client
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
    async fn repeated_handshake_on_same_stream_is_rejected() {
        let (mut client, _store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-a".into(),
                namespace: "default".into(),
                task_id: "task-1".into(),
            })),
        })
        .await
        .unwrap();
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-b".into(),
                namespace: "default".into(),
                task_id: "task-2".into(),
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(ReceiverStream::new(rx))
            .await
            .unwrap()
            .into_inner();

        stream
            .message()
            .await
            .unwrap()
            .expect("first handshake should receive initial state");
        let err = stream
            .message()
            .await
            .expect_err("second handshake should fail");
        assert_eq!(err.code(), tonic::Code::FailedPrecondition);
    }

    #[tokio::test]
    async fn metering_event_updates_enforcement_state() {
        let (mut client, store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        store
            .upsert(
                "agent-b",
                AgentConfig {
                    max_tokens_per_hour: Some(1_000),
                    fail_mode: "open".into(),
                    ..Default::default()
                },
            )
            .await;

        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-b".into(),
                namespace: "default".into(),
                task_id: "".into(),
            })),
        })
        .await
        .unwrap();
        tx.send(SidecarMessage {
            payload: Some(SP::Metering(MeteringEvent {
                model: "gpt-4o".into(),
                prompt_tokens: 700,
                output_tokens: 200,
                cost_microdollars: 5_000,
                timestamp_ms: 0,
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(ReceiverStream::new(rx))
            .await
            .unwrap()
            .into_inner();

        // First message: initial state after handshake
        let _ = stream.message().await.unwrap().unwrap();
        // Second message: updated state after metering event
        let msg2 = stream.message().await.unwrap().expect("updated state");
        let updated = match msg2.payload.unwrap() {
            hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
            other => panic!("unexpected: {other:?}"),
        };
        // 1000 - 900 = 100 remaining
        assert_eq!(updated.budget_remaining_tokens, 100);
        assert!(updated.allow_traffic);
    }

    #[tokio::test]
    async fn usage_snapshot_updates_enforcement_state() {
        let (mut client, store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        store
            .upsert(
                "agent-snapshot",
                AgentConfig {
                    max_tokens_per_hour: Some(5_000),
                    fail_mode: "open".into(),
                    ..Default::default()
                },
            )
            .await;

        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-snapshot".into(),
                namespace: "default".into(),
                task_id: "".into(),
            })),
        })
        .await
        .unwrap();
        tx.send(SidecarMessage {
            payload: Some(SP::Snapshot(UsageSnapshot {
                total_tokens_this_hour: 1200,
                total_cost_microdollars_today: 0,
                snapshot_timestamp_ms: 0,
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(ReceiverStream::new(rx))
            .await
            .unwrap()
            .into_inner();

        let _ = stream.message().await.unwrap().unwrap();
        let msg = stream.message().await.unwrap().expect("updated state");
        let updated = match msg.payload.unwrap() {
            hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
            other => panic!("unexpected: {other:?}"),
        };
        assert_eq!(updated.budget_remaining_tokens, 3_800);
        assert!(updated.allow_traffic);
    }

    #[tokio::test]
    async fn usage_snapshot_clamps_negative_cost() {
        let (mut client, store, _ledger): (
            AgentStreamServiceClient<Channel>,
            Arc<crate::agent_store::AgentStore>,
            Arc<crate::budget::BudgetLedger>,
        ) = spawn_test_server().await;

        store
            .upsert(
                "agent-negative-cost",
                AgentConfig {
                    max_cost_per_day_microdollars: Some(5_000_000),
                    fail_mode: "open".into(),
                    ..Default::default()
                },
            )
            .await;

        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tx.send(SidecarMessage {
            payload: Some(SP::Handshake(Handshake {
                agent_id: "agent-negative-cost".into(),
                namespace: "default".into(),
                task_id: "".into(),
            })),
        })
        .await
        .unwrap();
        tx.send(SidecarMessage {
            payload: Some(SP::Snapshot(UsageSnapshot {
                total_tokens_this_hour: 0,
                total_cost_microdollars_today: -2_000_000,
                snapshot_timestamp_ms: 0,
            })),
        })
        .await
        .unwrap();
        drop(tx);

        let mut stream = client
            .stream(ReceiverStream::new(rx))
            .await
            .unwrap()
            .into_inner();

        let _ = stream.message().await.unwrap().unwrap();
        let msg = stream.message().await.unwrap().expect("updated state");
        let updated = match msg.payload.unwrap() {
            hiveplane_grpc::agent_stream_v1::ctrl_message::Payload::State(s) => s,
            other => panic!("unexpected: {other:?}"),
        };
        assert_eq!(updated.budget_remaining_cost_microdollars, 5_000_000);
    }
}
