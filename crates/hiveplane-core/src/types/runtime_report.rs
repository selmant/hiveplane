use crate::types::agent::BudgetConfig;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeReportSource {
    pub cluster_id: Uuid,
    pub cluster_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RbacPreflightStatus {
    Pass,
    Warn,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RbacPreflightCheck {
    pub id: String,
    pub status: RbacPreflightStatus,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RbacPreflightReport {
    pub status: RbacPreflightStatus,
    pub install_scope: String,
    pub namespace: String,
    pub checks: Vec<RbacPreflightCheck>,
    pub summary: String,
    pub next_step: String,
    #[serde(with = "time::serde::rfc3339")]
    pub reported_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeReportRequest {
    pub source: RuntimeReportSource,
    #[serde(with = "time::serde::rfc3339")]
    pub reported_at: OffsetDateTime,
    #[serde(default)]
    pub quota_snapshots: Vec<RuntimeQuotaSnapshot>,
    #[serde(default)]
    pub task_execution_summaries: Vec<RuntimeTaskExecutionSummary>,
    #[serde(default)]
    pub audit_events: Vec<RuntimeAuditEvent>,
    /// Tasks currently waiting for human approval. Replaces the previous
    /// per-cluster snapshot on every report tick (older operators omit this field).
    #[serde(default)]
    pub pending_approvals: Vec<RuntimePendingApproval>,
}

/// A task sitting in `AwaitingApproval` phase, reported to the SaaS for frontend visibility.
/// Only non-sensitive metadata is included — the full prompt is truncated to 200 chars.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimePendingApproval {
    pub namespace: String,
    pub name: String,
    pub agent_ref: String,
    pub prompt_initiator: Option<String>,
    #[serde(default)]
    pub approvers: Vec<String>,
    pub timeout: Option<String>,
    /// First 200 chars of the task prompt for display purposes.
    pub prompt_preview: String,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeQuotaSnapshot {
    pub agent: RuntimeAgentIdentity,
    pub budget: Option<BudgetConfig>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<String>,
    pub enforcement_action: Option<String>,
    pub enforcement_reason: Option<String>,
    pub source_kind: String,
    pub source_ref: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeAgentIdentity {
    pub namespace: String,
    pub agent_name: String,
}

impl RuntimeAgentIdentity {
    pub fn normalized(
        namespace: impl AsRef<str>,
        agent_name: impl AsRef<str>,
    ) -> Result<Self, String> {
        Ok(Self {
            namespace: normalize_identity_segment(namespace, "namespace")?,
            agent_name: normalize_identity_segment(agent_name, "agentName")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeTaskExecutionIdentity {
    pub namespace: String,
    pub agent_name: String,
    pub task_name: String,
    pub history_ref: String,
    pub attempt: i32,
}

impl RuntimeTaskExecutionIdentity {
    pub fn normalized(
        namespace: impl AsRef<str>,
        agent_name: impl AsRef<str>,
        task_name: impl AsRef<str>,
        history_ref: impl AsRef<str>,
        attempt: i32,
    ) -> Result<Self, String> {
        if attempt <= 0 {
            return Err("attempt must be greater than zero".to_string());
        }

        Ok(Self {
            namespace: normalize_identity_segment(namespace, "namespace")?,
            agent_name: normalize_identity_segment(agent_name, "agentName")?,
            task_name: normalize_identity_segment(task_name, "taskName")?,
            history_ref: normalize_identity_segment(history_ref, "historyRef")?,
            attempt,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeBudgetUsageSummary {
    pub tokens_used: Option<i64>,
    pub cost_used_usd: Option<f64>,
    pub budget_action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeRecoverySummary {
    pub mode: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeTaskExecutionSummary {
    pub task: RuntimeTaskExecutionIdentity,
    pub approval_decision_id: Option<Uuid>,
    pub last_run_cost_usd: Option<f64>,
    pub last_run_duration_secs: Option<f64>,
    pub run_count: i32,
    pub recovery: RuntimeRecoverySummary,
    pub budget: RuntimeBudgetUsageSummary,
    #[serde(with = "time::serde::rfc3339")]
    pub summary_timestamp: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeAuditTargetIdentity {
    pub kind: String,
    pub namespace: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeAuditEvent {
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub event_type: String,
    pub outcome: String,
    pub target: RuntimeAuditTargetIdentity,
    pub payload: serde_json::Value,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
}

fn normalize_identity_segment(
    value: impl AsRef<str>,
    field: &'static str,
) -> Result<String, String> {
    let trimmed = value.as_ref().trim();
    if trimmed.is_empty() {
        return Err(format!("{field} must not be empty"));
    }

    Ok(trimmed.to_string())
}
