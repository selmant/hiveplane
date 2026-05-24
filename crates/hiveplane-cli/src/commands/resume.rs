use anyhow::Result;
use kube::api::{Patch, PatchParams};
use kube::{Api, Client};
use serde_json::json;

use hiveplane_core::Agent;

/// Resume a paused Agent by removing the `hiveplane.dev/paused` annotation.
pub async fn run(client: &Client, namespace: &str, agent_name: &str) -> Result<()> {
    let api: Api<Agent> = Api::namespaced(client.clone(), namespace);

    api.get(agent_name).await?;

    // JSON Merge Patch: setting a key to null removes it.
    let patch = json!({
        "metadata": {
            "annotations": { "hiveplane.dev/paused": null }
        }
    });

    api.patch(
        agent_name,
        &PatchParams::apply("hivectl"),
        &Patch::Merge(&patch),
    )
    .await?;

    println!("Agent {agent_name} resumed");
    Ok(())
}
