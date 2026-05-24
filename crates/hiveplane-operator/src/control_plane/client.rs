use reqwest::{Client, Method, Request, RequestBuilder, Url};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, fs};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::config::ControlPlaneConfig;
pub use hiveplane_core::types::managed_resource::ManagedResourceKind;
pub use hiveplane_core::types::runtime_report::{
    RbacPreflightReport, RbacPreflightStatus, RuntimeAgentIdentity, RuntimeAuditEvent,
    RuntimeAuditTargetIdentity, RuntimeBudgetUsageSummary, RuntimePendingApproval,
    RuntimeQuotaSnapshot, RuntimeRecoverySummary, RuntimeReportRequest, RuntimeReportSource,
    RuntimeTaskExecutionIdentity, RuntimeTaskExecutionSummary,
};

const REGISTER_PATH: &str = "v1/cluster/register";
const HEARTBEAT_PATH: &str = "v1/cluster/heartbeat";
const RESOURCE_SYNC_PATH: &str = "v1/cluster/resources/sync";
const RESOURCE_SYNC_REPORT_PATH: &str = "v1/cluster/resources/sync-report";
const RUNTIME_REPORT_PATH: &str = "v1/cluster/reports/runtime";
const DECISIONS_PATH: &str = "v1/cluster/decisions";
const CLUSTER_ID_HEADER: &str = "x-hiveplane-cluster-id";
const CLUSTER_CREDENTIAL_HEADER: &str = "x-hiveplane-cluster-credential";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeMetadata {
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ControlPlaneClient {
    http: Client,
    config: ControlPlaneConfig,
    register_url: Url,
    heartbeat_url: Url,
    sync_url: Url,
    sync_report_url: Url,
    runtime_report_url: Url,
    decisions_url: Url,
}

#[derive(Debug, Error)]
pub enum ControlPlaneClientError {
    #[error("failed to initialize control-plane client: {0}")]
    ClientInit(#[source] reqwest::Error),
    #[error("failed to read control-plane CA bundle `{path}`: {source}")]
    LoadCaBundle {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid control-plane CA bundle `{path}`: {source}")]
    InvalidCaBundle {
        path: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("failed to resolve control-plane endpoint `{path}` from `{base_url}`")]
    InvalidEndpoint {
        path: &'static str,
        base_url: String,
    },
    #[error("failed to build {endpoint} request: {source}")]
    BuildRequest {
        endpoint: &'static str,
        #[source]
        source: reqwest::Error,
    },
    #[error("{endpoint} request transport failed: {source}")]
    Transport {
        endpoint: &'static str,
        #[source]
        source: reqwest::Error,
    },
    #[error("{endpoint} request returned error status: {source}")]
    HttpStatus {
        endpoint: &'static str,
        #[source]
        source: reqwest::Error,
    },
    #[error("{endpoint} response decode failed: {source}")]
    DecodeResponse {
        endpoint: &'static str,
        #[source]
        source: reqwest::Error,
    },
    #[error("failed to persist rotated cluster credential: {0}")]
    PersistClusterCredential(#[source] kube::Error),
}

#[derive(Debug, Serialize)]
struct RegisterClusterRequest<'a> {
    cluster_name: &'a str,
    namespace: &'a str,
    helm_release_name: &'a str,
    kubernetes_version: Option<&'a str>,
    operator_version: Option<&'a str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeartbeatClusterRequest<'a> {
    kubernetes_version: Option<&'a str>,
    operator_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rbac_preflight_report: Option<&'a RbacPreflightReport>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterClusterResponse {
    pub cluster_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    #[serde(default)]
    pub cluster_credential: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub registered_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_heartbeat_at: Option<OffsetDateTime>,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResourceDelta {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub company_id: Uuid,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
    pub spec: serde_json::Value,
    pub desired_revision: i64,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredStateSyncResponse {
    pub next_revision: i64,
    pub items: Vec<DesiredResourceDelta>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncReportRequest {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub desired_revision: i64,
    pub status: SyncReportStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncReportStatus {
    Applied,
    Failed,
}

/// Action from a task decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskDecisionAction {
    Approve,
    Reject,
    Pause,
    Resume,
}

/// A single pending decision returned by the SaaS for the connector to apply.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDecision {
    pub id: Uuid,
    pub revision: i64,
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub action: TaskDecisionAction,
    pub actor_email: String,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Response from `GET /v1/cluster/decisions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDecisionsResponse {
    pub decisions: Vec<PendingDecision>,
    pub cursor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
struct DecisionAppliedRequest<'a> {
    status: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
}

impl ControlPlaneClient {
    pub fn new(config: ControlPlaneConfig) -> Result<Self, ControlPlaneClientError> {
        let http = build_http_client(&config)?;
        Self::with_http(http, config)
    }

    fn with_http(
        http: Client,
        config: ControlPlaneConfig,
    ) -> Result<Self, ControlPlaneClientError> {
        let register_url = Self::endpoint_url(&config, REGISTER_PATH)?;
        let heartbeat_url = Self::endpoint_url(&config, HEARTBEAT_PATH)?;
        let sync_url = Self::endpoint_url(&config, RESOURCE_SYNC_PATH)?;
        let sync_report_url = Self::endpoint_url(&config, RESOURCE_SYNC_REPORT_PATH)?;
        let runtime_report_url = Self::endpoint_url(&config, RUNTIME_REPORT_PATH)?;
        let decisions_url = Self::endpoint_url(&config, DECISIONS_PATH)?;

        Ok(Self {
            http,
            config,
            register_url,
            heartbeat_url,
            sync_url,
            sync_report_url,
            runtime_report_url,
            decisions_url,
        })
    }

    pub async fn register(
        &self,
        metadata: &RuntimeMetadata,
    ) -> Result<RegisterClusterResponse, ControlPlaneClientError> {
        let request = self.build_register_request(metadata)?;
        self.execute_json("register", request).await
    }

    pub async fn heartbeat(
        &self,
        metadata: &RuntimeMetadata,
        rbac_preflight_report: Option<&RbacPreflightReport>,
    ) -> Result<(), ControlPlaneClientError> {
        let request = self.build_heartbeat_request(metadata, rbac_preflight_report)?;
        self.execute("heartbeat", request).await
    }

    pub async fn fetch_desired_state(
        &self,
        after_revision: i64,
    ) -> Result<DesiredStateSyncResponse, ControlPlaneClientError> {
        let request = self.build_fetch_desired_state_request(after_revision)?;
        self.execute_json("resources/sync", request).await
    }

    pub async fn report_sync_result(
        &self,
        report: &SyncReportRequest,
    ) -> Result<(), ControlPlaneClientError> {
        let request = self.build_report_sync_result_request(report)?;
        self.execute("resources/sync-report", request).await
    }

    pub async fn report_runtime(
        &self,
        report: &RuntimeReportRequest,
    ) -> Result<(), ControlPlaneClientError> {
        let request = self.build_report_runtime_request(report)?;
        self.execute("reports/runtime", request).await
    }

    pub async fn fetch_decisions(
        &self,
        after_revision: i64,
    ) -> Result<PendingDecisionsResponse, ControlPlaneClientError> {
        let request = self.build_request(
            "decisions",
            self.signed_request(Method::GET, &self.decisions_url)
                .query(&[("after_revision", after_revision)]),
        )?;
        self.execute_json("decisions", request).await
    }

    pub async fn report_decision_applied(
        &self,
        decision_id: Uuid,
        apply_error: Option<&str>,
    ) -> Result<(), ControlPlaneClientError> {
        let url = self
            .decisions_url
            .join(&format!("{decision_id}/applied"))
            .unwrap_or_else(|_| self.decisions_url.clone());
        let body = DecisionAppliedRequest {
            status: if apply_error.is_none() {
                "applied"
            } else {
                "failed"
            },
            error: apply_error,
        };
        let request = self.build_request(
            "decisions/applied",
            self.signed_request(Method::POST, &url).json(&body),
        )?;
        self.execute("decisions/applied", request).await
    }

    pub fn runtime_report_source(&self) -> RuntimeReportSource {
        RuntimeReportSource {
            cluster_id: self.config.cluster_id,
            cluster_name: self.config.cluster_name.clone(),
        }
    }

    fn build_register_request(
        &self,
        metadata: &RuntimeMetadata,
    ) -> Result<Request, ControlPlaneClientError> {
        self.build_request(
            "register",
            self.signed_request(Method::POST, &self.register_url)
                .json(&RegisterClusterRequest {
                    cluster_name: &self.config.cluster_name,
                    namespace: &self.config.namespace,
                    helm_release_name: &self.config.helm_release_name,
                    kubernetes_version: metadata.kubernetes_version.as_deref(),
                    operator_version: metadata.operator_version.as_deref(),
                }),
        )
    }

    fn build_heartbeat_request(
        &self,
        metadata: &RuntimeMetadata,
        rbac_preflight_report: Option<&RbacPreflightReport>,
    ) -> Result<Request, ControlPlaneClientError> {
        self.build_request(
            "heartbeat",
            self.signed_request(Method::POST, &self.heartbeat_url)
                .json(&HeartbeatClusterRequest {
                    kubernetes_version: metadata.kubernetes_version.as_deref(),
                    operator_version: metadata.operator_version.as_deref(),
                    rbac_preflight_report,
                }),
        )
    }

    fn build_fetch_desired_state_request(
        &self,
        after_revision: i64,
    ) -> Result<Request, ControlPlaneClientError> {
        self.build_request(
            "resources/sync",
            self.signed_request(Method::GET, &self.sync_url)
                .query(&[("after_revision", after_revision)]),
        )
    }

    fn build_report_sync_result_request(
        &self,
        report: &SyncReportRequest,
    ) -> Result<Request, ControlPlaneClientError> {
        self.build_request(
            "resources/sync-report",
            self.signed_request(Method::POST, &self.sync_report_url)
                .json(report),
        )
    }

    fn build_report_runtime_request(
        &self,
        report: &RuntimeReportRequest,
    ) -> Result<Request, ControlPlaneClientError> {
        self.build_request(
            "reports/runtime",
            self.signed_request(Method::POST, &self.runtime_report_url)
                .json(report),
        )
    }

    fn endpoint_url(
        config: &ControlPlaneConfig,
        path: &'static str,
    ) -> Result<Url, ControlPlaneClientError> {
        config
            .api_base_url
            .join(path)
            .map_err(|_| ControlPlaneClientError::InvalidEndpoint {
                path,
                base_url: config.api_base_url.as_str().to_string(),
            })
    }

    fn signed_request(&self, method: Method, url: &Url) -> RequestBuilder {
        self.http
            .request(method, url.clone())
            .header(CLUSTER_ID_HEADER, self.config.cluster_id.to_string())
            .header(
                CLUSTER_CREDENTIAL_HEADER,
                self.config.cluster_secret.clone(),
            )
    }

    fn build_request(
        &self,
        endpoint: &'static str,
        request: RequestBuilder,
    ) -> Result<Request, ControlPlaneClientError> {
        request
            .build()
            .map_err(|source| ControlPlaneClientError::BuildRequest { endpoint, source })
    }

    async fn execute(
        &self,
        endpoint: &'static str,
        request: Request,
    ) -> Result<(), ControlPlaneClientError> {
        self.http
            .execute(request)
            .await
            .map_err(|source| ControlPlaneClientError::Transport { endpoint, source })?
            .error_for_status()
            .map_err(|source| ControlPlaneClientError::HttpStatus { endpoint, source })?;

        Ok(())
    }

    async fn execute_json<T>(
        &self,
        endpoint: &'static str,
        request: Request,
    ) -> Result<T, ControlPlaneClientError>
    where
        T: DeserializeOwned,
    {
        self.http
            .execute(request)
            .await
            .map_err(|source| ControlPlaneClientError::Transport { endpoint, source })?
            .error_for_status()
            .map_err(|source| ControlPlaneClientError::HttpStatus { endpoint, source })?
            .json()
            .await
            .map_err(|source| ControlPlaneClientError::DecodeResponse { endpoint, source })
    }
}

fn build_http_client(config: &ControlPlaneConfig) -> Result<Client, ControlPlaneClientError> {
    let mut builder = Client::builder().timeout(std::time::Duration::from_secs(10));

    if let Some(path) = config.ca_bundle_path.as_deref() {
        let pem = fs::read(path).map_err(|source| ControlPlaneClientError::LoadCaBundle {
            path: path.to_string(),
            source,
        })?;
        let cert = reqwest::Certificate::from_pem(&pem).map_err(|source| {
            ControlPlaneClientError::InvalidCaBundle {
                path: path.to_string(),
                source,
            }
        })?;
        builder = builder.add_root_certificate(cert);
    }

    if config.tls_skip_verify {
        tracing::warn!(
            "control-plane TLS certificate verification is disabled (tls_skip_verify=true)"
        );
        builder = builder.danger_accept_invalid_certs(true);
    }

    builder.build().map_err(ControlPlaneClientError::ClientInit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ControlPlaneConfig;
    use serde_json::{Value, json};
    use std::time::Duration;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn config() -> ControlPlaneConfig {
        ControlPlaneConfig {
            api_base_url: Url::parse("https://api.hiveplane.test/").unwrap(),
            cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap(),
            cluster_secret: "secret-123".to_string(),
            cluster_name: "lab-cluster".to_string(),
            namespace: "hiveplane-system".to_string(),
            helm_release_name: "hiveplane".to_string(),
            heartbeat_interval: Duration::from_secs(30),
            sync_interval: Duration::from_secs(15),
            ca_bundle_path: None,
            tls_skip_verify: false,
        }
    }

    fn metadata() -> RuntimeMetadata {
        RuntimeMetadata {
            kubernetes_version: Some("v1.31.0".to_string()),
            operator_version: Some("0.1.0".to_string()),
        }
    }

    fn parse_json_body(request: &Request) -> Value {
        serde_json::from_slice(
            request
                .body()
                .and_then(reqwest::Body::as_bytes)
                .expect("request body should be buffered"),
        )
        .expect("request body should be valid json")
    }

    #[test]
    fn register_request_matches_api_contract() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let request = client.build_register_request(&metadata()).unwrap();

        assert_eq!(request.method().as_str(), "POST");
        assert_eq!(
            request.url().as_str(),
            "https://api.hiveplane.test/v1/cluster/register"
        );
        assert_eq!(
            request.headers()[CLUSTER_ID_HEADER],
            "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
        );
        assert_eq!(request.headers()[CLUSTER_CREDENTIAL_HEADER], "secret-123");
        assert_eq!(
            parse_json_body(&request),
            json!({
                "cluster_name": "lab-cluster",
                "namespace": "hiveplane-system",
                "helm_release_name": "hiveplane",
                "kubernetes_version": "v1.31.0",
                "operator_version": "0.1.0"
            })
        );
    }

    #[test]
    fn heartbeat_request_matches_api_contract() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let request = client.build_heartbeat_request(&metadata(), None).unwrap();

        assert_eq!(request.method().as_str(), "POST");
        assert_eq!(
            request.url().as_str(),
            "https://api.hiveplane.test/v1/cluster/heartbeat"
        );
        assert_eq!(
            parse_json_body(&request),
            json!({
                "kubernetesVersion": "v1.31.0",
                "operatorVersion": "0.1.0"
            })
        );
    }

    #[test]
    fn heartbeat_request_includes_rbac_preflight_report_when_present() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let report = RbacPreflightReport {
            status: RbacPreflightStatus::Warn,
            install_scope: "cluster-wide".to_string(),
            namespace: "hiveplane-system".to_string(),
            checks: vec![],
            summary: "summary".to_string(),
            next_step: "next".to_string(),
            reported_at: OffsetDateTime::UNIX_EPOCH,
        };
        let request = client
            .build_heartbeat_request(&metadata(), Some(&report))
            .unwrap();

        assert_eq!(
            parse_json_body(&request),
            json!({
                "kubernetesVersion": "v1.31.0",
                "operatorVersion": "0.1.0",
                "rbacPreflightReport": {
                    "status": "warn",
                    "installScope": "cluster-wide",
                    "namespace": "hiveplane-system",
                    "checks": [],
                    "summary": "summary",
                    "nextStep": "next",
                    "reportedAt": "1970-01-01T00:00:00Z"
                }
            })
        );
    }

    #[test]
    fn fetch_desired_state_request_matches_api_contract() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let request = client.build_fetch_desired_state_request(27).unwrap();

        assert_eq!(request.method().as_str(), "GET");
        assert_eq!(
            request.url().as_str(),
            "https://api.hiveplane.test/v1/cluster/resources/sync?after_revision=27"
        );
        assert_eq!(
            request.headers()[CLUSTER_ID_HEADER],
            "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
        );
        assert_eq!(request.headers()[CLUSTER_CREDENTIAL_HEADER], "secret-123");
    }

    #[test]
    fn report_sync_result_request_matches_api_contract() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let request = client
            .build_report_sync_result_request(&SyncReportRequest {
                kind: ManagedResourceKind::AgentTask,
                namespace: "team-a".to_string(),
                name: "task-a".to_string(),
                desired_revision: 8,
                status: SyncReportStatus::Failed,
                error: Some("apply failed".to_string()),
            })
            .unwrap();

        assert_eq!(request.method().as_str(), "POST");
        assert_eq!(
            request.url().as_str(),
            "https://api.hiveplane.test/v1/cluster/resources/sync-report"
        );
        assert_eq!(
            parse_json_body(&request),
            json!({
                "kind": "AgentTask",
                "namespace": "team-a",
                "name": "task-a",
                "desired_revision": 8,
                "status": "failed",
                "error": "apply failed"
            })
        );
    }

    #[test]
    fn report_runtime_request_matches_api_contract() {
        let client = ControlPlaneClient::with_http(Client::new(), config()).unwrap();
        let request = client
            .build_report_runtime_request(&RuntimeReportRequest {
                source: RuntimeReportSource {
                    cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap(),
                    cluster_name: "lab-cluster".to_string(),
                },
                reported_at: OffsetDateTime::UNIX_EPOCH,
                quota_snapshots: vec![RuntimeQuotaSnapshot {
                    agent: RuntimeAgentIdentity {
                        namespace: "team-a".to_string(),
                        agent_name: "agent-a".to_string(),
                    },
                    budget: None,
                    current_tokens: 120,
                    current_cost_microdollars: 1_500_000,
                    current_cost_usd: 1.5,
                    budget_status: Some("ok".to_string()),
                    enforcement_action: None,
                    enforcement_reason: None,
                    source_kind: "agent-status".to_string(),
                    source_ref: Some("rv-17".to_string()),
                    captured_at: OffsetDateTime::UNIX_EPOCH,
                }],
                task_execution_summaries: vec![RuntimeTaskExecutionSummary {
                    task: RuntimeTaskExecutionIdentity {
                        namespace: "team-a".to_string(),
                        agent_name: "agent-a".to_string(),
                        task_name: "task-a".to_string(),
                        history_ref: "team-a/agent-a/task-a/1-123.jsonl".to_string(),
                        attempt: 1,
                    },
                    approval_decision_id: Some(
                        Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap(),
                    ),
                    last_run_cost_usd: Some(0.25),
                    last_run_duration_secs: Some(9.5),
                    run_count: 2,
                    recovery: RuntimeRecoverySummary {
                        mode: Some("resume".to_string()),
                        detail: Some("from history".to_string()),
                    },
                    budget: RuntimeBudgetUsageSummary {
                        tokens_used: Some(99),
                        cost_used_usd: Some(0.25),
                        budget_action: Some("pause".to_string()),
                    },
                    summary_timestamp: OffsetDateTime::UNIX_EPOCH,
                    captured_at: OffsetDateTime::UNIX_EPOCH,
                }],
                audit_events: vec![RuntimeAuditEvent {
                    actor_type: "operator".to_string(),
                    actor_id: Some("operator-1".to_string()),
                    event_type: "runtime.budget_exceeded".to_string(),
                    outcome: "exceeded".to_string(),
                    target: RuntimeAuditTargetIdentity {
                        kind: "Agent".to_string(),
                        namespace: Some("team-a".to_string()),
                        name: Some("agent-a".to_string()),
                    },
                    payload: json!({"status":"exceeded"}),
                    occurred_at: OffsetDateTime::UNIX_EPOCH,
                }],
                pending_approvals: vec![],
            })
            .unwrap();

        assert_eq!(request.method().as_str(), "POST");
        assert_eq!(
            request.url().as_str(),
            "https://api.hiveplane.test/v1/cluster/reports/runtime"
        );
        assert_eq!(
            parse_json_body(&request),
            json!({
                "source": {
                    "clusterId": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                    "clusterName": "lab-cluster"
                },
                "reportedAt": "1970-01-01T00:00:00Z",
                "quotaSnapshots": [
                    {
                        "agent": {
                            "namespace": "team-a",
                            "agentName": "agent-a"
                        },
                        "budget": null,
                        "currentTokens": 120,
                        "currentCostMicrodollars": 1500000,
                        "currentCostUsd": 1.5,
                        "budgetStatus": "ok",
                        "enforcementAction": null,
                        "enforcementReason": null,
                        "sourceKind": "agent-status",
                        "sourceRef": "rv-17",
                        "capturedAt": "1970-01-01T00:00:00Z"
                    }
                ],
                "taskExecutionSummaries": [
                    {
                        "task": {
                            "namespace": "team-a",
                            "agentName": "agent-a",
                            "taskName": "task-a",
                            "historyRef": "team-a/agent-a/task-a/1-123.jsonl",
                            "attempt": 1
                        },
                        "approvalDecisionId": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                        "lastRunCostUsd": 0.25,
                        "lastRunDurationSecs": 9.5,
                        "runCount": 2,
                        "recovery": {
                            "mode": "resume",
                            "detail": "from history"
                        },
                        "budget": {
                            "tokensUsed": 99,
                            "costUsedUsd": 0.25,
                            "budgetAction": "pause"
                        },
                        "summaryTimestamp": "1970-01-01T00:00:00Z",
                        "capturedAt": "1970-01-01T00:00:00Z"
                    }
                ],
                "auditEvents": [
                    {
                        "actorType": "operator",
                        "actorId": "operator-1",
                        "eventType": "runtime.budget_exceeded",
                        "outcome": "exceeded",
                        "target": {
                            "kind": "Agent",
                            "namespace": "team-a",
                            "name": "agent-a"
                        },
                        "payload": {
                            "status": "exceeded"
                        },
                        "occurredAt": "1970-01-01T00:00:00Z"
                    }
                ],
                "pendingApprovals": []
            })
        );
    }

    #[test]
    fn build_http_client_rejects_missing_ca_bundle_path() {
        let mut config = config();
        config.ca_bundle_path = Some("/definitely/missing-ca.pem".to_string());

        let error = build_http_client(&config).expect_err("missing ca bundle should fail");

        assert!(matches!(
            error,
            ControlPlaneClientError::LoadCaBundle { .. }
        ));
    }

    #[test]
    fn build_http_client_accepts_tls_skip_verify_override() {
        let mut config = config();
        config.tls_skip_verify = true;

        build_http_client(&config).expect("tls skip verify should still build client");
    }
}
