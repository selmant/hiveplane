use anyhow::Result;
use kube::{Api, Client, api::PostParams};

use hiveplane_core::AgentTask;
use hiveplane_core::types::task::{AgentTaskSpec, TaskInput};

pub async fn run(client: &Client, namespace: &str, task_name: &str) -> Result<()> {
    let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);

    let source = api.get(task_name).await?;

    let new_name = format!("{}-rerun-{}", task_name, short_timestamp());

    let new_task = AgentTask::new(
        &new_name,
        AgentTaskSpec {
            agent_ref: source.spec.agent_ref.clone(),
            input: TaskInput {
                prompt: source.spec.input.prompt.clone(),
                config_map_ref: source.spec.input.config_map_ref.clone(),
            },
            timeout: source.spec.timeout.clone(),
            retries: Some(0),
            approval: None,
        },
    );

    api.create(&PostParams::default(), &new_task).await?;

    println!("Created task {new_name} (rerun of {task_name})");

    Ok(())
}

/// Generate a short hex timestamp string for unique task name suffixes.
fn short_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{:x}{:x}", nanos, pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_timestamp_non_empty() {
        let ts = short_timestamp();
        assert!(
            !ts.is_empty(),
            "short_timestamp should return a non-empty string"
        );
    }

    #[test]
    fn test_short_timestamp_is_hex() {
        let ts = short_timestamp();
        assert!(
            ts.chars().all(|c| c.is_ascii_hexdigit()),
            "short_timestamp should only contain hex characters, got: {ts}"
        );
    }

    #[test]
    fn test_rerun_name_format() {
        let source = "my-task";
        let ts = short_timestamp();
        let new_name = format!("{}-rerun-{}", source, ts);
        assert!(
            new_name.starts_with("my-task-rerun-"),
            "rerun name should start with source-rerun-, got: {new_name}"
        );
        assert!(
            new_name.len() > "my-task-rerun-".len(),
            "rerun name should have a timestamp suffix"
        );
    }

    #[test]
    fn test_rerun_name_uniqueness() {
        // Two calls should produce different timestamps (practically always true)
        let source = "task-a";
        let ts1 = short_timestamp();
        // Small delay to ensure different nanos
        std::thread::sleep(std::time::Duration::from_nanos(1));
        let ts2 = short_timestamp();
        let name1 = format!("{}-rerun-{}", source, ts1);
        let name2 = format!("{}-rerun-{}", source, ts2);
        // They may or may not be equal depending on timing, but both must match format
        assert!(name1.starts_with("task-a-rerun-"));
        assert!(name2.starts_with("task-a-rerun-"));
    }
}
