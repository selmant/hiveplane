use hiveplane_core::types::agent::BudgetConfig;
use hiveplane_core::types::runtime_report::{
    RuntimeAgentIdentity, RuntimeAuditEvent, RuntimeAuditTargetIdentity, RuntimeBudgetUsageSummary,
    RuntimeQuotaSnapshot as CoreRuntimeQuotaSnapshot, RuntimeRecoverySummary, RuntimeReportRequest,
    RuntimeReportSource as CoreRuntimeReportSource, RuntimeTaskExecutionIdentity,
    RuntimeTaskExecutionSummary,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
pub type AgentIdentity = RuntimeAgentIdentity;
pub type TaskExecutionIdentity = RuntimeTaskExecutionIdentity;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSnapshot {
    pub agent: AgentIdentity,
    pub budget: Option<BudgetConfig>,
    pub current_tokens: i64,
    /// Cost in USD for direct browser display.
    pub current_cost_usd: f64,
    pub budget_status: Option<String>,
    pub enforcement_action: Option<String>,
    pub enforcement_reason: Option<String>,
    pub source_kind: String,
    pub source_ref: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentQuotaRuntimeState {
    pub current_tokens: i64,
    /// Cost in USD for direct browser display.
    pub current_cost_usd: f64,
    pub budget_status: Option<String>,
    pub enforcement_action: Option<String>,
    pub enforcement_reason: Option<String>,
    pub source_kind: String,
    pub source_ref: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentQuotaView {
    pub agent: AgentIdentity,
    pub desired_revision: i64,
    pub budget: Option<BudgetConfig>,
    pub runtime: Option<AgentQuotaRuntimeState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyQuotaRuntimeState {
    pub current_tokens: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<String>,
    pub enforcement_action: Option<String>,
    pub enforcement_reason: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub captured_at: Option<OffsetDateTime>,
    pub paused_agents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyQuotaView {
    pub company_id: uuid::Uuid,
    pub budget: Option<BudgetConfig>,
    pub runtime: CompanyQuotaRuntimeState,
}

pub type BudgetUsageSummary = RuntimeBudgetUsageSummary;
pub type RecoverySummary = RuntimeRecoverySummary;
pub type TaskExecutionSummary = RuntimeTaskExecutionSummary;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecutionSummaryCollection {
    pub items: Vec<TaskExecutionSummary>,
}

impl TaskExecutionSummaryCollection {
    pub fn new(items: Vec<TaskExecutionSummary>) -> Self {
        Self { items }
    }
}

pub type AuditTargetIdentity = RuntimeAuditTargetIdentity;
pub type AuditEvent = RuntimeAuditEvent;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventCollection {
    pub items: Vec<AuditEvent>,
}

impl AuditEventCollection {
    pub fn new(items: Vec<AuditEvent>) -> Self {
        Self { items }
    }
}

pub type RuntimeReportSource = CoreRuntimeReportSource;
pub type RuntimeReport = RuntimeReportRequest;
pub type RuntimeQuotaSnapshot = CoreRuntimeQuotaSnapshot;
pub use hiveplane_core::types::runtime_report::RuntimePendingApproval;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn agent_identity_normalization_trims_values() {
        let agent =
            AgentIdentity::normalized(" default ", " agent-a ").expect("agent should normalize");
        assert_eq!(agent.namespace, "default");
        assert_eq!(agent.agent_name, "agent-a");
    }

    #[test]
    fn task_identity_normalization_rejects_invalid_attempt() {
        let result =
            TaskExecutionIdentity::normalized("default", "agent-a", "task-a", "history", 0);
        assert!(result.is_err());
    }

    #[test]
    fn quota_view_serializes_with_runtime_shape() {
        let value = serde_json::to_value(AgentQuotaView {
            agent: AgentIdentity::normalized("default", "agent-a").expect("agent identity"),
            desired_revision: 7,
            budget: None,
            runtime: Some(AgentQuotaRuntimeState {
                current_tokens: 12,
                current_cost_usd: 0.25,
                budget_status: Some("ok".to_string()),
                enforcement_action: None,
                enforcement_reason: None,
                source_kind: "runtime-status".to_string(),
                source_ref: Some("report-1".to_string()),
                captured_at: OffsetDateTime::UNIX_EPOCH,
            }),
        })
        .expect("quota view should serialize");

        assert!(value.get("desiredRevision").is_some());
        assert!(value.get("runtime").is_some());
    }

    #[test]
    fn runtime_report_serialization_round_trip_preserves_shape() {
        let reported_at = OffsetDateTime::UNIX_EPOCH;
        let payload = RuntimeReport {
            source: RuntimeReportSource {
                cluster_id: Uuid::nil(),
                cluster_name: "demo-cluster".to_string(),
            },
            reported_at,
            quota_snapshots: vec![RuntimeQuotaSnapshot {
                agent: AgentIdentity::normalized("default", "agent-a").expect("valid agent"),
                budget: None,
                current_tokens: 10,
                current_cost_microdollars: 1_250_000,
                current_cost_usd: 1.25,
                budget_status: Some("ok".to_string()),
                enforcement_action: None,
                enforcement_reason: None,
                source_kind: "runtime_status".to_string(),
                source_ref: Some("rev-17".to_string()),
                captured_at: reported_at,
            }],
            task_execution_summaries: vec![TaskExecutionSummary {
                task: TaskExecutionIdentity::normalized(
                    "default",
                    "agent-a",
                    "task-a",
                    "default/agent-a/task-a/1-123.jsonl",
                    1,
                )
                .expect("valid task identity"),
                approval_decision_id: Some(
                    Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap(),
                ),
                last_run_cost_usd: Some(0.42),
                last_run_duration_secs: Some(12.5),
                run_count: 2,
                recovery: RecoverySummary {
                    mode: Some("resume".to_string()),
                    detail: Some("Recovered from previous assignment".to_string()),
                },
                budget: BudgetUsageSummary {
                    tokens_used: Some(410),
                    cost_used_usd: Some(0.42),
                    budget_action: Some("pause".to_string()),
                },
                summary_timestamp: reported_at,
                captured_at: reported_at,
            }],
            audit_events: vec![AuditEvent {
                actor_type: "cluster".to_string(),
                actor_id: Some("cluster-1".to_string()),
                event_type: "sync_report".to_string(),
                outcome: "applied".to_string(),
                target: AuditTargetIdentity {
                    kind: "AgentTask".to_string(),
                    namespace: Some("default".to_string()),
                    name: Some("task-a".to_string()),
                },
                payload: json!({"desiredRevision": 17}),
                occurred_at: reported_at,
            }],
            pending_approvals: vec![],
        };

        let serialized = serde_json::to_value(&payload).expect("payload should serialize");
        assert!(serialized.get("quotaSnapshots").is_some());
        assert!(serialized.get("taskExecutionSummaries").is_some());
        assert!(serialized.get("auditEvents").is_some());

        let round_tripped: RuntimeReport =
            serde_json::from_value(serialized).expect("payload should deserialize");
        assert_eq!(round_tripped.source, payload.source);
        assert_eq!(round_tripped.reported_at, payload.reported_at);
        assert_eq!(round_tripped.quota_snapshots.len(), 1);
        assert_eq!(
            round_tripped.quota_snapshots[0].agent,
            payload.quota_snapshots[0].agent
        );
        assert_eq!(
            round_tripped.quota_snapshots[0].budget_status,
            payload.quota_snapshots[0].budget_status
        );
        assert_eq!(
            round_tripped.task_execution_summaries,
            payload.task_execution_summaries
        );
        assert_eq!(round_tripped.audit_events, payload.audit_events);
    }
}
