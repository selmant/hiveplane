use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Human-in-the-loop approval configuration for a task.
#[derive(Deserialize, Serialize, Clone, Debug, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalPolicy {
    /// When true the task starts in AwaitingApproval and waits for the
    /// `hiveplane.dev/approved-by` annotation before proceeding.
    #[serde(default)]
    pub required: bool,

    /// Optional list of subjects (email/username) allowed to approve.
    /// When empty all subjects are allowed.
    #[serde(default)]
    pub approvers: Vec<String>,

    /// Timeout for approval (e.g., "1h", "24h"). When the timeout elapses
    /// without approval the task transitions to Failed.
    #[serde(default)]
    pub timeout: Option<String>,
}

/// A unit of work assigned to an agent.
#[derive(CustomResource, Deserialize, Serialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "hiveplane.dev",
    version = "v1alpha1",
    kind = "AgentTask",
    namespaced
)]
#[kube(status = "AgentTaskStatus")]
#[kube(shortname = "at")]
#[kube(
    printcolumn = r#"{"name":"Agent", "type":"string", "jsonPath":".spec.agentRef"}"#,
    printcolumn = r#"{"name":"Phase", "type":"string", "jsonPath":".status.phase"}"#,
    printcolumn = r#"{"name":"Age", "type":"date", "jsonPath":".metadata.creationTimestamp"}"#
)]
#[serde(rename_all = "camelCase")]
pub struct AgentTaskSpec {
    /// Reference to the Agent that should execute this task.
    pub agent_ref: String,

    /// Task input.
    pub input: TaskInput,

    /// Maximum execution time (e.g., "10m", "1h").
    #[serde(default)]
    pub timeout: Option<String>,

    /// Number of retries on failure.
    #[serde(default)]
    pub retries: Option<u32>,

    /// Human-in-the-loop approval gate. When set with `required: true` the
    /// task waits in AwaitingApproval before a pod is assigned.
    #[serde(default)]
    pub approval: Option<ApprovalPolicy>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentTaskStatus {
    /// Task phase: Pending, Running, Succeeded, Failed.
    #[serde(default)]
    pub phase: Option<TaskPhase>,

    /// Human-readable status message.
    #[serde(default)]
    pub message: Option<String>,

    /// Name of the agent pod executing this task.
    #[serde(default)]
    pub assigned_pod: Option<String>,

    /// Number of attempts made.
    #[serde(default)]
    pub attempts: u32,

    /// Timestamp when the task started running.
    #[serde(default)]
    pub start_time: Option<String>,

    /// Timestamp when the task completed.
    #[serde(default)]
    pub completion_time: Option<String>,

    /// Storage path of the execution history record. INSP-03
    #[serde(default)]
    pub history_ref: Option<String>,

    /// Cost of the last run in USD. INSP-04
    #[serde(default)]
    pub last_run_cost: Option<f64>,

    /// Duration of the last run in seconds. INSP-04
    #[serde(default)]
    pub last_run_duration_secs: Option<f64>,

    /// Total number of completed runs. INSP-04
    #[serde(default)]
    pub run_count: Option<u32>,
}

#[derive(Deserialize, Serialize, Clone, Debug, JsonSchema, PartialEq)]
pub enum TaskPhase {
    Pending,
    Running,
    Succeeded,
    Failed,
    AwaitingApproval,
}

#[derive(Deserialize, Serialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    /// The prompt or instruction for the agent.
    pub prompt: String,

    /// Optional reference to a ConfigMap with additional context.
    #[serde(default)]
    pub config_map_ref: Option<String>,
}

#[cfg(test)]
#[path = "task_test.rs"]
mod tests;
