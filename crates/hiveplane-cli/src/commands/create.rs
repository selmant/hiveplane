use anyhow::{Result, bail};
use kube::{Api, Client, api::PostParams};

use hiveplane_core::{Agent, AgentTask};

pub async fn run(client: &Client, namespace: &str, file: &str) -> Result<()> {
    let content = std::fs::read_to_string(file)?;
    for doc in split_yaml_docs(&content) {
        create_from_yaml(client, namespace, doc).await?;
    }

    Ok(())
}

async fn create_from_yaml(client: &Client, namespace: &str, yaml: &str) -> Result<()> {
    let kind = detect_kind(yaml)?;
    let pp = PostParams::default();

    match kind.as_str() {
        "Agent" => {
            let resource: Agent = serde_yaml::from_str(yaml)?;
            let name = resource.metadata.name.as_deref().unwrap_or("<unknown>");
            let api: Api<Agent> = Api::namespaced(client.clone(), namespace);
            api.create(&pp, &resource).await?;
            println!("agent/{name} created");
        }
        "AgentTask" => {
            let resource: AgentTask = serde_yaml::from_str(yaml)?;
            let name = resource.metadata.name.as_deref().unwrap_or("<unknown>");
            let api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);
            api.create(&pp, &resource).await?;
            println!("agenttask/{name} created");
        }
        _ => bail!("Unknown kind: {kind}. Supported: Agent, AgentTask"),
    }

    Ok(())
}

pub fn detect_kind(yaml: &str) -> Result<String> {
    let value: serde_json::Value = serde_yaml::from_str(yaml)?;
    value
        .get("kind")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .ok_or_else(|| anyhow::anyhow!("YAML missing 'kind' field"))
}

pub fn split_yaml_docs(content: &str) -> Vec<&str> {
    content
        .split("\n---")
        .map(str::trim)
        .filter(|doc| !doc.is_empty())
        .collect()
}
