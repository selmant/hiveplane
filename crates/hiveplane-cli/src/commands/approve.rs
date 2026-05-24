use anyhow::Result;
use kube::api::{Patch, PatchParams};
use kube::{Api, Client};

use hiveplane_core::AgentTask;

pub async fn run(client: &Client, namespace: &str, task_name: &str, approver: &str) -> Result<()> {
    let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);

    // Confirm the task exists before patching
    api.get(task_name).await?;

    let patch = serde_json::json!({
        "metadata": {
            "annotations": {
                "hiveplane.dev/approved-by": approver,
            }
        }
    });

    api.patch(
        task_name,
        &PatchParams::apply("hivectl"),
        &Patch::Merge(&patch),
    )
    .await?;

    println!("Task {task_name} approved by {approver}");
    Ok(())
}
