use anyhow::{Result, anyhow};
use kube::{Api, Client, api::DeleteParams};

use hiveplane_core::{Agent, AgentTask};

use super::dispatch_resource_type;

pub async fn run(client: &Client, namespace: &str, resource: &str, name: &str) -> Result<()> {
    dispatch_resource_type(
        resource,
        |resource| anyhow!("Unknown resource type: {resource}"),
        || async {
            let api: Api<Agent> = Api::namespaced(client.clone(), namespace);
            api.delete(name, &DeleteParams::default()).await?;
            println!("agent/{name} deleted");
            Ok(())
        },
        || async {
            let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);
            api.delete(name, &DeleteParams::default()).await?;
            println!("agenttask/{name} deleted");
            Ok(())
        },
    )
    .await
}
