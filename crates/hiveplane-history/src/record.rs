use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns the storage path for a history record.
/// Format: `{namespace}/{agent}/{task}/{attempt}-{epoch_ms}.jsonl`
pub fn history_path(
    namespace: &str,
    agent: &str,
    task: &str,
    attempt: u32,
    epoch_ms: u64,
) -> String {
    format!(
        "{}/{}/{}/{}-{}.jsonl",
        namespace, agent, task, attempt, epoch_ms
    )
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BudgetSnapshot {
    pub tokens_used: u64,
    pub cost_used_usd: f64,
    pub budget_action: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum HistoryEntry {
    Message {
        role: String,
        content: String,
        model: Option<String>,
        timestamp_ms: u64,
    },
    ToolCall {
        tool_name: String,
        arguments: String,
        result: Option<String>,
        timestamp_ms: u64,
    },
    Summary {
        total_tokens: u64,
        total_cost_usd: f64,
        task_input: String,
        final_output: Option<String>,
        duration_secs: f64,
    },
    Error {
        reason: String,
        timestamp_ms: u64,
    },
    /// Safety detection event — never stores raw matched text, only metadata.
    SafetyEvent {
        /// "pii_redaction" | "prompt_injection" | "egress_blocked"
        kind: String,
        /// "monitor" | "enforce"
        mode: String,
        /// "request" | "response"
        direction: String,
        /// (class, count) pairs — e.g. ("aws_key", 1), ("email", 2)
        detections: Vec<(String, u32)>,
        timestamp_ms: u64,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub schema_version: String,
    pub namespace: String,
    pub agent: String,
    pub task: String,
    pub attempt: u32,
    pub epoch_ms: u64,
    pub budget_snapshot: Option<BudgetSnapshot>,
    pub entries: Vec<HistoryEntry>,
}

impl HistoryRecord {
    pub fn new(namespace: &str, agent: &str, task: &str, attempt: u32) -> Self {
        let epoch_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Self {
            schema_version: "v1".to_string(),
            namespace: namespace.to_string(),
            agent: agent.to_string(),
            task: task.to_string(),
            attempt,
            epoch_ms,
            budget_snapshot: None,
            entries: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "record_test.rs"]
mod tests;
