use crate::bootstrap::ClusterConnectionHealth;
use crate::db::types::{
    AuditActorType, AuditEventType, AuditOutcome, AuditTargetKind, BudgetStatus, EnforcementAction,
    QuotaSourceKind,
};
use crate::read_models::{
    AgentIdentity, AuditEvent as ReadModelAuditEvent, AuditTargetIdentity, BudgetUsageSummary,
    QuotaSnapshot as ReadModelQuotaSnapshot, RecoverySummary, TaskExecutionIdentity,
    TaskExecutionSummary as ReadModelTaskExecutionSummary,
};
use crate::resources::types::{
    DesiredResource, DesiredResourceInput, DesiredResourceSyncState, ManagedResourceIdentity,
    ManagedResourceKind,
};
use hiveplane_core::types::agent::BudgetConfig;
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Company {
    pub id: Uuid,
    pub display_name: String,
    pub slug: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub company_id: Uuid,
    pub email_normalized: String,
    pub password_hash: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerContext {
    pub company: Company,
    pub user: User,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct LlmSecretRef {
    pub id: Uuid,
    pub company_id: Uuid,
    pub name: String,
    pub provider: String,
    pub namespace: String,
    pub secret_name: String,
    pub description: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLlmSecretRef {
    pub name: String,
    pub provider: String,
    pub namespace: String,
    pub secret_name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ModelProfile {
    pub id: Uuid,
    pub company_id: Uuid,
    pub name: String,
    pub provider: String,
    pub model_name: String,
    pub default_secret_ref: Option<String>,
    pub description: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewModelProfile {
    pub name: String,
    pub provider: String,
    pub model_name: String,
    pub default_secret_ref: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct CompanyQuotaPolicyRecord {
    pub company_id: Uuid,
    pub budget_config_json: Option<Value>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub captured_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompanyQuotaPolicy {
    pub company_id: Uuid,
    pub budget: Option<BudgetConfig>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub captured_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompanyQuotaPolicyInput {
    pub budget: Option<BudgetConfig>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub captured_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CompanyQuotaPausedAgent {
    pub company_id: Uuid,
    pub namespace: String,
    pub agent_name: String,
    pub paused_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCompany {
    pub display_name: String,
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOwnerUser {
    pub email_normalized: String,
    pub password_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateCompanyWithOwner {
    pub company: NewCompany,
    pub owner: NewOwnerUser,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ClusterInstall {
    pub cluster_id: Uuid,
    pub company_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub credential_hash: String,
    pub bootstrap_credential_hash: Option<String>,
    pub registered_at: Option<OffsetDateTime>,
    pub last_heartbeat_at: Option<OffsetDateTime>,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterInstallInput {
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterConnection {
    pub cluster_id: Uuid,
    pub company_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub registered_at: Option<OffsetDateTime>,
    pub last_heartbeat_at: Option<OffsetDateTime>,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerClusterStatus {
    pub cluster: ClusterConnection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedCluster {
    pub cluster_id: Uuid,
    pub company_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
}

impl ClusterInstall {
    pub fn connection(&self) -> ClusterConnection {
        ClusterConnection {
            cluster_id: self.cluster_id,
            company_id: self.company_id,
            cluster_name: self.cluster_name.clone(),
            namespace: self.namespace.clone(),
            helm_release_name: self.helm_release_name.clone(),
            registered_at: self.registered_at,
            last_heartbeat_at: self.last_heartbeat_at,
            kubernetes_version: self.kubernetes_version.clone(),
            operator_version: self.operator_version.clone(),
            updated_at: self.updated_at,
        }
    }

    pub fn owner_status(&self) -> OwnerClusterStatus {
        OwnerClusterStatus {
            cluster: self.connection(),
        }
    }

    pub fn authenticated_cluster(&self) -> AuthenticatedCluster {
        AuthenticatedCluster {
            cluster_id: self.cluster_id,
            company_id: self.company_id,
            cluster_name: self.cluster_name.clone(),
            namespace: self.namespace.clone(),
            helm_release_name: self.helm_release_name.clone(),
        }
    }
}

impl ClusterConnection {
    pub fn health_at(
        &self,
        now: OffsetDateTime,
        heartbeat_grace_secs: i64,
    ) -> ClusterConnectionHealth {
        ClusterConnectionHealth::derive(
            self.registered_at,
            self.last_heartbeat_at,
            now,
            heartbeat_grace_secs,
        )
    }
}

impl OwnerClusterStatus {
    pub fn health_at(
        &self,
        now: OffsetDateTime,
        heartbeat_grace_secs: i64,
    ) -> ClusterConnectionHealth {
        self.cluster.health_at(now, heartbeat_grace_secs)
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DesiredResourceRecord {
    pub company_id: Uuid,
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub spec_json: Value,
    pub annotations_json: Value,
    pub desired_revision: i64,
    pub sync_state: DesiredResourceSyncState,
    pub last_synced_revision: Option<i64>,
    pub last_synced_at: Option<OffsetDateTime>,
    pub last_sync_error: Option<String>,
    pub deleted_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl DesiredResourceRecord {
    pub fn into_desired_resource(self) -> DesiredResource {
        DesiredResource {
            company_id: self.company_id,
            identity: ManagedResourceIdentity::new(self.kind, self.namespace, self.name),
            spec: self.spec_json,
            annotations: serde_json::from_value(self.annotations_json).unwrap_or_default(),
            desired_revision: self.desired_revision,
            sync_state: self.sync_state,
            last_synced_revision: self.last_synced_revision,
            last_synced_at: self.last_synced_at,
            last_sync_error: self.last_sync_error,
            deleted_at: self.deleted_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct QuotaSnapshotRecord {
    pub company_id: Uuid,
    pub agent_namespace: String,
    pub agent_name: String,
    pub budget_config_json: Option<Value>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub source_kind: QuotaSourceKind,
    pub source_ref: Option<String>,
    pub captured_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaSnapshotInput {
    pub agent_namespace: String,
    pub agent_name: String,
    pub budget_config_json: Option<Value>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub source_kind: QuotaSourceKind,
    pub source_ref: Option<String>,
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaSnapshot {
    pub company_id: Uuid,
    pub agent_namespace: String,
    pub agent_name: String,
    pub budget_config_json: Option<Value>,
    pub current_tokens: i64,
    pub current_cost_microdollars: i64,
    pub current_cost_usd: f64,
    pub budget_status: Option<BudgetStatus>,
    pub enforcement_action: Option<EnforcementAction>,
    pub enforcement_reason: Option<String>,
    pub source_kind: QuotaSourceKind,
    pub source_ref: Option<String>,
    pub captured_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl QuotaSnapshotRecord {
    pub fn into_quota_snapshot(self) -> QuotaSnapshot {
        QuotaSnapshot {
            company_id: self.company_id,
            agent_namespace: self.agent_namespace,
            agent_name: self.agent_name,
            budget_config_json: self.budget_config_json,
            current_tokens: self.current_tokens,
            current_cost_microdollars: self.current_cost_microdollars,
            current_cost_usd: self.current_cost_usd,
            budget_status: self.budget_status,
            enforcement_action: self.enforcement_action,
            enforcement_reason: self.enforcement_reason,
            source_kind: self.source_kind,
            source_ref: self.source_ref,
            captured_at: self.captured_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

impl CompanyQuotaPolicyRecord {
    pub fn into_company_quota_policy(self) -> CompanyQuotaPolicy {
        CompanyQuotaPolicy {
            company_id: self.company_id,
            budget: self
                .budget_config_json
                .and_then(|raw| serde_json::from_value(raw).ok()),
            current_tokens: self.current_tokens,
            current_cost_microdollars: self.current_cost_microdollars,
            current_cost_usd: self.current_cost_usd,
            budget_status: self.budget_status,
            enforcement_action: self.enforcement_action,
            enforcement_reason: self.enforcement_reason,
            captured_at: self.captured_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

impl From<QuotaSnapshot> for ReadModelQuotaSnapshot {
    fn from(value: QuotaSnapshot) -> Self {
        Self {
            agent: AgentIdentity {
                namespace: value.agent_namespace,
                agent_name: value.agent_name,
            },
            budget: value
                .budget_config_json
                .and_then(|raw| serde_json::from_value(raw).ok()),
            current_tokens: value.current_tokens,
            current_cost_usd: value.current_cost_usd,
            budget_status: value.budget_status.map(|s| s.to_string()),
            enforcement_action: value.enforcement_action.map(|s| s.to_string()),
            enforcement_reason: value.enforcement_reason,
            source_kind: value.source_kind.to_string(),
            source_ref: value.source_ref,
            captured_at: value.captured_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct TaskExecutionSummaryRecord {
    pub company_id: Uuid,
    pub task_namespace: String,
    pub agent_name: String,
    pub task_name: String,
    pub history_ref: String,
    pub attempt: i32,
    pub approval_decision_id: Option<Uuid>,
    pub last_run_cost_usd: Option<f64>,
    pub last_run_duration_secs: Option<f64>,
    pub run_count: i32,
    pub recovery_mode: Option<String>,
    pub recovery_summary: Option<String>,
    pub budget_tokens_used: Option<i64>,
    pub budget_cost_used_usd: Option<f64>,
    pub budget_action: Option<String>,
    pub summary_timestamp: OffsetDateTime,
    pub captured_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskExecutionSummaryInput {
    pub task_namespace: String,
    pub agent_name: String,
    pub task_name: String,
    pub history_ref: String,
    pub attempt: i32,
    pub approval_decision_id: Option<Uuid>,
    pub last_run_cost_usd: Option<f64>,
    pub last_run_duration_secs: Option<f64>,
    pub run_count: i32,
    pub recovery_mode: Option<String>,
    pub recovery_summary: Option<String>,
    pub budget_tokens_used: Option<i64>,
    pub budget_cost_used_usd: Option<f64>,
    pub budget_action: Option<String>,
    pub summary_timestamp: OffsetDateTime,
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskExecutionSummary {
    pub company_id: Uuid,
    pub task_namespace: String,
    pub agent_name: String,
    pub task_name: String,
    pub history_ref: String,
    pub attempt: i32,
    pub approval_decision_id: Option<Uuid>,
    pub last_run_cost_usd: Option<f64>,
    pub last_run_duration_secs: Option<f64>,
    pub run_count: i32,
    pub recovery_mode: Option<String>,
    pub recovery_summary: Option<String>,
    pub budget_tokens_used: Option<i64>,
    pub budget_cost_used_usd: Option<f64>,
    pub budget_action: Option<String>,
    pub summary_timestamp: OffsetDateTime,
    pub captured_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl TaskExecutionSummaryRecord {
    pub fn into_task_execution_summary(self) -> TaskExecutionSummary {
        TaskExecutionSummary {
            company_id: self.company_id,
            task_namespace: self.task_namespace,
            agent_name: self.agent_name,
            task_name: self.task_name,
            history_ref: self.history_ref,
            attempt: self.attempt,
            approval_decision_id: self.approval_decision_id,
            last_run_cost_usd: self.last_run_cost_usd,
            last_run_duration_secs: self.last_run_duration_secs,
            run_count: self.run_count,
            recovery_mode: self.recovery_mode,
            recovery_summary: self.recovery_summary,
            budget_tokens_used: self.budget_tokens_used,
            budget_cost_used_usd: self.budget_cost_used_usd,
            budget_action: self.budget_action,
            summary_timestamp: self.summary_timestamp,
            captured_at: self.captured_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

impl From<TaskExecutionSummary> for ReadModelTaskExecutionSummary {
    fn from(value: TaskExecutionSummary) -> Self {
        Self {
            task: TaskExecutionIdentity {
                namespace: value.task_namespace,
                agent_name: value.agent_name,
                task_name: value.task_name,
                history_ref: value.history_ref,
                attempt: value.attempt,
            },
            approval_decision_id: value.approval_decision_id,
            last_run_cost_usd: value.last_run_cost_usd,
            last_run_duration_secs: value.last_run_duration_secs,
            run_count: value.run_count,
            recovery: RecoverySummary {
                mode: value.recovery_mode,
                detail: value.recovery_summary,
            },
            budget: BudgetUsageSummary {
                tokens_used: value.budget_tokens_used,
                cost_used_usd: value.budget_cost_used_usd,
                budget_action: value.budget_action,
            },
            summary_timestamp: value.summary_timestamp,
            captured_at: value.captured_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct AuditEventRecord {
    pub id: i64,
    pub company_id: Uuid,
    pub actor_type: AuditActorType,
    pub actor_id: Option<String>,
    pub event_type: AuditEventType,
    pub outcome: AuditOutcome,
    pub target_kind: AuditTargetKind,
    pub target_namespace: Option<String>,
    pub target_name: Option<String>,
    pub payload_json: Value,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewAuditEvent {
    pub actor_type: AuditActorType,
    pub actor_id: Option<String>,
    pub event_type: AuditEventType,
    pub outcome: AuditOutcome,
    pub target_kind: String,
    pub target_namespace: Option<String>,
    pub target_name: Option<String>,
    pub payload_json: Value,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEvent {
    pub id: i64,
    pub company_id: Uuid,
    pub actor_type: AuditActorType,
    pub actor_id: Option<String>,
    pub event_type: AuditEventType,
    pub outcome: AuditOutcome,
    pub target_kind: String,
    pub target_namespace: Option<String>,
    pub target_name: Option<String>,
    pub payload_json: Value,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
}

impl AuditEventRecord {
    pub fn into_audit_event(self) -> AuditEvent {
        AuditEvent {
            id: self.id,
            company_id: self.company_id,
            actor_type: self.actor_type,
            actor_id: self.actor_id,
            event_type: self.event_type,
            outcome: self.outcome,
            target_kind: self.target_kind.to_string(),
            target_namespace: self.target_namespace,
            target_name: self.target_name,
            payload_json: self.payload_json,
            occurred_at: self.occurred_at,
            created_at: self.created_at,
        }
    }
}

impl From<AuditEvent> for ReadModelAuditEvent {
    fn from(value: AuditEvent) -> Self {
        Self {
            actor_type: value.actor_type.to_string(),
            actor_id: value.actor_id,
            event_type: value.event_type.to_string(),
            outcome: value.outcome.to_string(),
            target: AuditTargetIdentity {
                kind: value.target_kind,
                namespace: value.target_namespace,
                name: value.target_name,
            },
            payload: value.payload_json,
            occurred_at: value.occurred_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesiredResourceSyncUpdate {
    pub identity: ManagedResourceIdentity,
    pub desired_revision: i64,
    pub sync_state: DesiredResourceSyncState,
    pub last_sync_error: Option<String>,
    pub last_synced_at: OffsetDateTime,
}

impl DesiredResourceSyncUpdate {
    pub fn applied(
        identity: ManagedResourceIdentity,
        desired_revision: i64,
        last_synced_at: OffsetDateTime,
    ) -> Self {
        Self {
            identity,
            desired_revision,
            sync_state: DesiredResourceSyncState::Applied,
            last_sync_error: None,
            last_synced_at,
        }
    }

    pub fn failed(
        identity: ManagedResourceIdentity,
        desired_revision: i64,
        last_sync_error: impl Into<String>,
        last_synced_at: OffsetDateTime,
    ) -> Self {
        Self {
            identity,
            desired_revision,
            sync_state: DesiredResourceSyncState::Failed,
            last_sync_error: Some(last_sync_error.into()),
            last_synced_at,
        }
    }
}

impl From<DesiredResourceInput> for ManagedResourceIdentity {
    fn from(value: DesiredResourceInput) -> Self {
        value.identity
    }
}

/// Input for inserting a new task decision.
#[derive(Debug, Clone)]
pub struct NewTaskDecision {
    pub id: Uuid,
    pub company_id: Uuid,
    pub cluster_id: Uuid,
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub action: crate::db::types::TaskDecisionAction,
    pub actor_user_id: Option<Uuid>,
    pub actor_email: String,
    pub reason: Option<String>,
}

/// A task decision row returned from the DB for the connector to apply.
#[derive(Debug, Clone)]
pub struct TaskDecision {
    pub id: Uuid,
    pub revision: i64,
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub action: crate::db::types::TaskDecisionAction,
    pub actor_email: String,
    pub reason: Option<String>,
    pub created_at: OffsetDateTime,
}

/// A row returned from `pending_task_approvals` for the frontend list.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PendingTaskApprovalRow {
    pub id: Uuid,
    pub cluster_id: Uuid,
    pub namespace: String,
    pub name: String,
    pub agent_ref: String,
    pub prompt_initiator: Option<String>,
    pub approvers: serde_json::Value,
    pub timeout: Option<String>,
    pub prompt_preview: String,
    pub requested_at: OffsetDateTime,
    pub reported_at: OffsetDateTime,
}

/// Input for upserting a single task that is awaiting approval.
#[derive(Debug, Clone)]
pub struct PendingTaskApprovalInput {
    pub namespace: String,
    pub name: String,
    pub agent_ref: String,
    pub prompt_initiator: Option<String>,
    pub approvers: serde_json::Value,
    pub timeout: Option<String>,
    pub prompt_preview: String,
    pub requested_at: OffsetDateTime,
}
