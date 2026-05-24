use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecoveryMode {
    FreshStart,
    Resume,
}

#[derive(Debug, Clone)]
pub struct RecoveryContext {
    pub mode: RecoveryMode,
    pub messages: Vec<RecoveryMessage>,
}

async fn load_configmap_data(
    configmap_name: Option<&str>,
    namespace: Option<&str>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let configmap_name = configmap_name?;
    let namespace = namespace?;

    let result = tokio::time::timeout(Duration::from_secs(5), async {
        let client = kube::Client::try_default().await.ok()?;
        let configmaps: kube::Api<k8s_openapi::api::core::v1::ConfigMap> =
            kube::Api::namespaced(client, namespace);
        let cm = configmaps.get(configmap_name).await.ok()?;
        cm.data
    })
    .await;

    match result {
        Ok(data) => data,
        Err(_) => {
            tracing::warn!(configmap = configmap_name, "configmap load timed out");
            None
        }
    }
}

pub async fn load_task_attempt_from_configmap(
    configmap_name: Option<&str>,
    namespace: Option<&str>,
) -> Option<u32> {
    load_configmap_data(configmap_name, namespace)
        .await?
        .get("taskAttempt")
        .and_then(|value| value.parse().ok())
}

pub async fn load_recovery_context_from_configmap(
    configmap_name: Option<&str>,
    namespace: Option<&str>,
) -> Option<RecoveryContext> {
    let data = load_configmap_data(configmap_name, namespace).await?;

    let mode_str = data.get("recoveryMode")?;
    let mode = match mode_str.as_str() {
        "fresh-start" => RecoveryMode::FreshStart,
        "resume" => RecoveryMode::Resume,
        _ => return None,
    };

    let messages_str = data.get("recoveryMessages")?;
    let messages: Vec<RecoveryMessage> = serde_json::from_str(messages_str).ok()?;

    Some(RecoveryContext { mode, messages })
}

/// Load recovery context from the task's input ConfigMap.
///
/// Returns None when:
/// - task_name or namespace is None (not running as a task)
/// - K8s client unavailable (not running in-cluster)
/// - ConfigMap has no recoveryMode key (normal, non-recovery startup)
/// - Parse errors on recovery data
pub async fn load_recovery_context(
    task_name: Option<&str>,
    namespace: Option<&str>,
) -> Option<RecoveryContext> {
    let configmap_name = task_name.map(|task| format!("agenttask-{}-input", task));
    load_recovery_context_from_configmap(configmap_name.as_deref(), namespace).await
}

/// Apply recovery context to an outgoing LLM request body.
///
/// - FreshStart: prepends a system message summarizing prior conversation
/// - Resume: prepends historical messages as-is to the messages array
///
/// Returns modified body bytes, or original bytes unchanged on error/empty messages.
pub fn apply_recovery_to_request(body_bytes: &[u8], ctx: &RecoveryContext) -> Vec<u8> {
    if ctx.messages.is_empty() {
        return body_bytes.to_vec();
    }

    let mut body: serde_json::Value = match serde_json::from_slice(body_bytes) {
        Ok(v) => v,
        Err(_) => return body_bytes.to_vec(),
    };

    let messages = match body.get_mut("messages").and_then(|m| m.as_array_mut()) {
        Some(arr) => arr,
        None => return body_bytes.to_vec(),
    };

    match ctx.mode {
        RecoveryMode::FreshStart => {
            let summary = ctx
                .messages
                .iter()
                .map(|m| format!("{}: {}", m.role, m.content))
                .collect::<Vec<_>>()
                .join("\n");
            let system_msg = serde_json::json!({
                "role": "system",
                "content": format!("Continuing from previous session. Prior conversation:\n{}", summary),
            });
            messages.insert(0, system_msg);
        }
        RecoveryMode::Resume => {
            let recovery_msgs: Vec<serde_json::Value> = ctx
                .messages
                .iter()
                .map(|m| {
                    serde_json::json!({
                        "role": m.role,
                        "content": m.content,
                    })
                })
                .collect();
            // Insert in reverse order at position 0 to preserve ordering
            for msg in recovery_msgs.into_iter().rev() {
                messages.insert(0, msg);
            }
        }
    }

    serde_json::to_vec(&body).unwrap_or_else(|_| body_bytes.to_vec())
}

#[cfg(test)]
#[path = "recovery_test.rs"]
mod tests;
