use anyhow::{Result, anyhow};
use kube::{Api, Client, api::ListParams};

use hiveplane_core::{Agent, AgentTask};

use super::{VALID_RESOURCE_TYPES, dispatch_resource_type};
use crate::output::{fmt_opt, format_age, print_table};

pub async fn run(client: &Client, namespace: &str, resource: &str) -> Result<()> {
    dispatch_resource_type(
        resource,
        |resource| {
            anyhow!("Unknown resource type: {resource}. Valid types: {VALID_RESOURCE_TYPES}")
        },
        || list_agents(Api::namespaced(client.clone(), namespace)),
        || list_tasks(Api::namespaced(client.clone(), namespace)),
    )
    .await
}

pub async fn run_all_namespaces(client: &Client, resource: &str) -> Result<()> {
    dispatch_resource_type(
        resource,
        |resource| {
            anyhow!("Unknown resource type: {resource}. Valid types: {VALID_RESOURCE_TYPES}")
        },
        || list_agents(Api::all(client.clone())),
        || list_tasks(Api::all(client.clone())),
    )
    .await
}

fn agent_row(agent: &Agent) -> Vec<String> {
    let status = agent.status.as_ref();
    let template = &agent.spec.template;
    let model_name = template
        .model
        .as_ref()
        .map(|m| format!("{}/{}", m.provider, m.name))
        .unwrap_or_else(|| "<none>".to_string());
    vec![
        agent.metadata.name.clone().unwrap_or_default(),
        template.runtime.to_string(),
        model_name,
        status
            .map(|s| s.desired_replicas.to_string())
            .unwrap_or_else(|| "0".into()),
        status
            .map(|s| s.ready_replicas.to_string())
            .unwrap_or_else(|| "0".into()),
        fmt_opt(&status.and_then(|s| s.phase.as_ref())),
        format_age(&agent.metadata.creation_timestamp),
    ]
}

fn task_row(task: &AgentTask) -> Vec<String> {
    let status = task.status.as_ref();
    vec![
        task.metadata.name.clone().unwrap_or_default(),
        task.spec.agent_ref.clone(),
        fmt_opt(&status.and_then(|s| s.phase.as_ref())),
        status
            .map(|s| s.attempts.to_string())
            .unwrap_or_else(|| "0".into()),
        format_age(&task.metadata.creation_timestamp),
    ]
}

async fn list_agents(api: Api<Agent>) -> Result<()> {
    let list = api.list(&ListParams::default()).await?;
    let rows: Vec<Vec<String>> = list.items.iter().map(agent_row).collect();
    print_table(
        &[
            "NAME", "RUNTIME", "MODEL", "DESIRED", "READY", "PHASE", "AGE",
        ],
        &rows,
    );
    Ok(())
}

async fn list_tasks(api: Api<AgentTask>) -> Result<()> {
    let list = api.list(&ListParams::default()).await?;
    let rows: Vec<Vec<String>> = list.items.iter().map(task_row).collect();
    print_table(&["NAME", "AGENT", "PHASE", "ATTEMPTS", "AGE"], &rows);
    Ok(())
}
