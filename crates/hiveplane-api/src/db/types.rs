use std::{fmt, str::FromStr};

/// Actor type for audit events stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum AuditActorType {
    Cluster,
    Operator,
    Owner,
}

impl AuditActorType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            AuditActorType::Cluster => "cluster",
            AuditActorType::Operator => "operator",
            AuditActorType::Owner => "owner",
        }
    }
}

impl fmt::Display for AuditActorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuditActorType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "cluster" => Ok(AuditActorType::Cluster),
            "operator" => Ok(AuditActorType::Operator),
            "owner" => Ok(AuditActorType::Owner),
            other => Err(format!("unknown actor type: `{other}`")),
        }
    }
}

/// Event type for audit events stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text")]
pub enum AuditEventType {
    #[sqlx(rename = "sync-report")]
    SyncReport,
    #[sqlx(rename = "runtime.budget_exceeded")]
    RuntimeBudgetExceeded,
    #[sqlx(rename = "runtime.budget_recovered")]
    RuntimeBudgetRecovered,
    #[sqlx(rename = "runtime.task_enforcement")]
    RuntimeTaskEnforcement,
    #[sqlx(rename = "owner-resource-write")]
    OwnerResourceWrite,
    #[sqlx(rename = "owner-quota-update")]
    OwnerQuotaUpdate,
    #[sqlx(rename = "owner-decision")]
    OwnerDecision,
}

impl AuditEventType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            AuditEventType::SyncReport => "sync-report",
            AuditEventType::RuntimeBudgetExceeded => "runtime.budget_exceeded",
            AuditEventType::RuntimeBudgetRecovered => "runtime.budget_recovered",
            AuditEventType::RuntimeTaskEnforcement => "runtime.task_enforcement",
            AuditEventType::OwnerResourceWrite => "owner-resource-write",
            AuditEventType::OwnerQuotaUpdate => "owner-quota-update",
            AuditEventType::OwnerDecision => "owner-decision",
        }
    }
}

impl fmt::Display for AuditEventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuditEventType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "sync-report" => Ok(AuditEventType::SyncReport),
            "runtime.budget_exceeded" => Ok(AuditEventType::RuntimeBudgetExceeded),
            "runtime.budget_recovered" => Ok(AuditEventType::RuntimeBudgetRecovered),
            "runtime.task_enforcement" => Ok(AuditEventType::RuntimeTaskEnforcement),
            "owner-resource-write" => Ok(AuditEventType::OwnerResourceWrite),
            "owner-quota-update" => Ok(AuditEventType::OwnerQuotaUpdate),
            "owner-decision" => Ok(AuditEventType::OwnerDecision),
            other => Err(format!("unknown event type: `{other}`")),
        }
    }
}

/// Outcome for audit events stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum AuditOutcome {
    Applied,
    Failed,
    Exceeded,
    Recovered,
    Reported,
    Success,
    Rejected,
}

impl AuditOutcome {
    pub const fn as_str(&self) -> &'static str {
        match self {
            AuditOutcome::Applied => "applied",
            AuditOutcome::Failed => "failed",
            AuditOutcome::Exceeded => "exceeded",
            AuditOutcome::Recovered => "recovered",
            AuditOutcome::Reported => "reported",
            AuditOutcome::Success => "success",
            AuditOutcome::Rejected => "rejected",
        }
    }
}

impl fmt::Display for AuditOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuditOutcome {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "applied" => Ok(AuditOutcome::Applied),
            "failed" => Ok(AuditOutcome::Failed),
            "success" => Ok(AuditOutcome::Success),
            "rejected" => Ok(AuditOutcome::Rejected),
            "exceeded" => Ok(AuditOutcome::Exceeded),
            "recovered" => Ok(AuditOutcome::Recovered),
            "reported" => Ok(AuditOutcome::Reported),
            other => Err(format!("unknown outcome: `{other}`")),
        }
    }
}

/// Target resource kind for audit events stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text")]
pub enum AuditTargetKind {
    Agent,
    AgentTask,
}

impl fmt::Display for AuditTargetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuditTargetKind::Agent => write!(f, "Agent"),
            AuditTargetKind::AgentTask => write!(f, "AgentTask"),
        }
    }
}

/// Budget status for quota snapshots stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum BudgetStatus {
    Ok,
    Exceeded,
}

impl BudgetStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            BudgetStatus::Ok => "ok",
            BudgetStatus::Exceeded => "exceeded",
        }
    }
}

impl fmt::Display for BudgetStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BudgetStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ok" => Ok(BudgetStatus::Ok),
            "exceeded" => Ok(BudgetStatus::Exceeded),
            other => Err(format!("unknown budget status: `{other}`")),
        }
    }
}

/// Enforcement action for quota snapshots stored in the DB.
/// Mirrors `hiveplane_core::types::agent::BudgetAction`.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum EnforcementAction {
    Pause,
    Alert,
    Throttle,
}

impl EnforcementAction {
    pub const fn as_str(&self) -> &'static str {
        match self {
            EnforcementAction::Pause => "pause",
            EnforcementAction::Alert => "alert",
            EnforcementAction::Throttle => "throttle",
        }
    }
}

impl fmt::Display for EnforcementAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EnforcementAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pause" => Ok(EnforcementAction::Pause),
            "alert" => Ok(EnforcementAction::Alert),
            "throttle" => Ok(EnforcementAction::Throttle),
            other => Err(format!("unknown enforcement action: `{other}`")),
        }
    }
}

/// Source kind for quota snapshots stored in the DB.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text")]
pub enum QuotaSourceKind {
    #[sqlx(rename = "runtime-status")]
    RuntimeStatus,
}

impl QuotaSourceKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            QuotaSourceKind::RuntimeStatus => "runtime-status",
        }
    }
}

impl fmt::Display for QuotaSourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for QuotaSourceKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "agent-status" | "runtime-status" => Ok(QuotaSourceKind::RuntimeStatus),
            other => Err(format!("unknown source kind: `{other}`")),
        }
    }
}

/// Action carried by a task decision record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskDecisionAction {
    Approve,
    Reject,
    Pause,
    Resume,
}

impl TaskDecisionAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Reject => "reject",
            Self::Pause => "pause",
            Self::Resume => "resume",
        }
    }
}

impl fmt::Display for TaskDecisionAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TaskDecisionAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "approve" => Ok(Self::Approve),
            "reject" => Ok(Self::Reject),
            "pause" => Ok(Self::Pause),
            "resume" => Ok(Self::Resume),
            other => Err(format!("unknown task decision action: `{other}`")),
        }
    }
}

impl serde::Serialize for TaskDecisionAction {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for TaskDecisionAction {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}
