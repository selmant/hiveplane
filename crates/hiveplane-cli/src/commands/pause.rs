use anyhow::Result;
use kube::api::{Patch, PatchParams};
use kube::{Api, Client};

use hiveplane_core::Agent;

/// Pause an Agent by setting the `hiveplane.dev/paused: "true"` annotation.
/// The operator detects this and scales the Deployment to 0.
pub async fn run(client: &Client, namespace: &str, agent_name: &str) -> Result<()> {
    let api: Api<Agent> = Api::namespaced(client.clone(), namespace);

    api.get(agent_name).await?;

    let patch = serde_json::json!({
        "metadata": {
            "annotations": { "hiveplane.dev/paused": "true" }
        }
    });

    api.patch(
        agent_name,
        &PatchParams::apply("hivectl"),
        &Patch::Merge(&patch),
    )
    .await?;

    println!("Agent {agent_name} paused");
    Ok(())
}
