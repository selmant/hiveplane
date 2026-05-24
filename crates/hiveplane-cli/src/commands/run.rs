use anyhow::Result;
use kube::{Api, Client, api::PostParams};

use hiveplane_core::AgentTask;
use hiveplane_core::types::task::{AgentTaskSpec, AgentTaskStatus, TaskInput, TaskPhase};

const RUN_TASK_NAME_PREFIX: &str = "hivectl-run-";

pub async fn run(
    client: &Client,
    namespace: &str,
    agent: &str,
    prompt: &str,
    timeout: &str,
) -> Result<()> {
    let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);

    let task_name = build_task_name();
    let task = build_run_task(&task_name, agent, prompt, timeout);

    println!("Creating task {task_name} for agent {agent}...");
    api.create(&PostParams::default(), &task).await?;

    // Poll until terminal state
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;

        let task = api.get(&task_name).await?;
        let status: Option<&AgentTaskStatus> = task.status.as_ref();
        let phase = status.and_then(|s| s.phase.as_ref());

        match phase {
            Some(TaskPhase::Succeeded) => {
                println!("Task succeeded.");
                if let Some(msg) = status.and_then(|s| s.message.as_ref()) {
                    println!("{msg}");
                }
                return Ok(());
            }
            Some(TaskPhase::Failed) => {
                let msg = status
                    .and_then(|s| s.message.as_ref())
                    .map(|s| s.as_str())
                    .unwrap_or("no details");
                anyhow::bail!("Task failed: {msg}");
            }
            Some(TaskPhase::AwaitingApproval) => {
                println!("Task is awaiting approval. Run: hivectl approve {task_name}");
            }
            Some(phase) => {
                tracing::debug!("Task phase: {phase:?}");
            }
            None => {
                tracing::debug!("Task has no phase yet");
            }
        }
    }
}

fn build_task_name() -> String {
    format!("{RUN_TASK_NAME_PREFIX}{}", &uuid_v4()[..8])
}

fn build_run_task(task_name: &str, agent: &str, prompt: &str, timeout: &str) -> AgentTask {
    AgentTask::new(
        task_name,
        AgentTaskSpec {
            agent_ref: agent.to_string(),
            input: TaskInput {
                prompt: prompt.to_string(),
                config_map_ref: None,
            },
            timeout: Some(timeout.to_string()),
            retries: Some(0),
            approval: None,
        },
    )
}

/// Generate a simple pseudo-random hex string (no external dep needed).
fn uuid_v4() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    // Mix time and PID for sufficient uniqueness for task names
    format!("{:x}{:x}", nanos, pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_task_name_uses_expected_prefix_and_suffix_length() {
        let name = build_task_name();
        assert!(name.starts_with(RUN_TASK_NAME_PREFIX));
        let suffix = name.trim_start_matches(RUN_TASK_NAME_PREFIX);
        assert_eq!(suffix.len(), 8);
    }

    #[test]
    fn test_build_run_task_sets_expected_defaults() {
        let task = build_run_task("hivectl-run-1234abcd", "research-agent", "hello", "15m");
        assert_eq!(task.metadata.name.as_deref(), Some("hivectl-run-1234abcd"));
        assert_eq!(task.spec.agent_ref, "research-agent");
        assert_eq!(task.spec.input.prompt, "hello");
        assert_eq!(task.spec.input.config_map_ref, None);
        assert_eq!(task.spec.timeout.as_deref(), Some("15m"));
        assert_eq!(task.spec.retries, Some(0));
    }

    #[test]
    fn test_uuid_v4_returns_hex_like_content() {
        let value = uuid_v4();
        assert!(value.len() >= 8);
        assert!(value.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
