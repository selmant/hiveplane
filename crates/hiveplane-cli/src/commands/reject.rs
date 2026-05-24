use anyhow::Result;
use kube::api::{Patch, PatchParams};
use kube::{Api, Client};

use hiveplane_core::AgentTask;

pub async fn run(
    client: &Client,
    namespace: &str,
    task_name: &str,
    rejector: &str,
    reason: Option<&str>,
) -> Result<()> {
    let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);

    api.get(task_name).await?;

    let mut annotations = serde_json::json!({
        "hiveplane.dev/rejected-by": rejector,
    });

    if let Some(r) = reason {
        annotations["hiveplane.dev/rejection-reason"] = serde_json::json!(r);
    }

    let patch = serde_json::json!({ "metadata": { "annotations": annotations } });

    api.patch(
        task_name,
        &PatchParams::apply("hivectl"),
        &Patch::Merge(&patch),
    )
    .await?;

    println!("Task {task_name} rejected by {rejector}");
    Ok(())
}
