use anyhow::Result;
use futures::AsyncBufReadExt;
use futures::TryStreamExt;
use k8s_openapi::api::core::v1::Pod;
use kube::{Api, Client, api::ListParams, api::LogParams};

pub async fn run(
    client: &Client,
    namespace: &str,
    agent: &str,
    pod_name: Option<&str>,
    follow: bool,
) -> Result<()> {
    let pod_api: Api<Pod> = Api::namespaced(client.clone(), namespace);

    let target_pod = match pod_name {
        Some(name) => name.to_string(),
        None => find_agent_pod(client, namespace, agent).await?,
    };

    let lp = LogParams {
        follow,
        ..Default::default()
    };

    if follow {
        let mut lines = pod_api.log_stream(&target_pod, &lp).await?.lines();
        while let Some(line) = lines.try_next().await? {
            println!("{line}");
        }
    } else {
        let logs = pod_api.logs(&target_pod, &lp).await?;
        print!("{logs}");
    }

    Ok(())
}

/// Find the first pod belonging to an agent deployment.
async fn find_agent_pod(client: &Client, namespace: &str, agent: &str) -> Result<String> {
    let label_selector = format!("hiveplane.dev/agent={agent}");
    let pod_api: Api<Pod> = Api::namespaced(client.clone(), namespace);
    let pods = pod_api
        .list(&ListParams::default().labels(&label_selector))
        .await?;

    let pod = pods
        .items
        .first()
        .ok_or_else(|| anyhow::anyhow!("No pods found for agent {agent}"))?;

    pod.metadata
        .name
        .clone()
        .ok_or_else(|| anyhow::anyhow!("Pod has no name"))
}
