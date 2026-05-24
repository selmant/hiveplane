use anyhow::{Result, anyhow};
use kube::{Api, Client};

use hiveplane_core::types::task::AgentTaskStatus;
use hiveplane_core::{Agent, AgentTask};

use super::{VALID_RESOURCE_TYPES, dispatch_resource_type};
use crate::output::format_age;

pub async fn run(client: &Client, namespace: &str, resource: &str, name: &str) -> Result<()> {
    dispatch_resource_type(
        resource,
        |resource| {
            anyhow!("Unknown resource type: {resource}. Valid types: {VALID_RESOURCE_TYPES}")
        },
        || describe_agent(Api::namespaced(client.clone(), namespace), name),
        || describe_task(Api::namespaced(client.clone(), namespace), name),
    )
    .await
}

async fn describe_agent(api: Api<Agent>, name: &str) -> Result<()> {
    let agent = api.get(name).await?;
    let meta = &agent.metadata;
    let spec = &agent.spec;
    let status = agent.status.as_ref();

    println!("Name:       {}", meta.name.as_deref().unwrap_or(""));
    println!("Namespace:  {}", meta.namespace.as_deref().unwrap_or(""));
    println!("Age:        {}", format_age(&meta.creation_timestamp));
    println!("Phase:      {:?}", status.and_then(|s| s.phase.as_ref()));
    println!("Image:      {}", spec.template.image);
    println!("Runtime:    {}", spec.template.runtime);
    if let Some(model) = &spec.template.model {
        println!("Model:      {}/{}", model.provider, model.name);
        if let Some(secret) = &model.secret_ref {
            println!("ModelSecret:{secret}");
        }
    }
    if let Some(s) = status {
        println!(
            "Replicas:   {}/{} ready",
            s.ready_replicas, s.desired_replicas
        );
    }
    if let Some(scaling) = &spec.scaling {
        println!();
        println!("Scaling:");
        println!(
            "  Min: {}  Max: {}",
            scaling.min_replicas, scaling.max_replicas
        );
        for metric in &scaling.metrics {
            println!("  Metric: {:?} target={}", metric.type_, metric.target);
        }
    }
    if let Some(budget) = &spec.budget {
        println!();
        println!("Budget:");
        if let Some(tokens) = budget.max_tokens_per_hour {
            println!("  Max tokens/hr: {tokens}");
        }
        if let Some(cost) = budget.max_cost_per_day {
            println!("  Max cost/day:  ${cost:.2}");
        }
        if let Some(action) = &budget.action {
            println!("  Action:        {action:?}");
        }
        if let Some(models) = &budget.allowed_models
            && !models.is_empty()
        {
            println!("  Allowed models: {}", models.join(", "));
        }
    }
    if let Some(security) = &spec.template.security_context {
        println!();
        println!("Sandbox:");
        println!("  Level:         {:?}", security.sandbox_level);
        if !security.allowed_endpoints.is_empty() {
            println!("  Endpoints:     {}", security.allowed_endpoints.join(", "));
        }
    }

    Ok(())
}

async fn describe_task(api: Api<AgentTask>, name: &str) -> Result<()> {
    let task = api.get(name).await?;
    let meta = &task.metadata;
    let spec = &task.spec;
    let status = task.status.as_ref();

    println!("Name:       {}", meta.name.as_deref().unwrap_or(""));
    println!("Namespace:  {}", meta.namespace.as_deref().unwrap_or(""));
    println!("Age:        {}", format_age(&meta.creation_timestamp));
    println!("Phase:      {:?}", status.and_then(|s| s.phase.as_ref()));
    println!("Agent:      {}", spec.agent_ref);
    if let Some(s) = status {
        println!("Attempts:   {}", s.attempts);
        if let Some(pod) = &s.assigned_pod {
            println!("Pod:        {pod}");
        }
        if let Some(start_time) = &s.start_time {
            println!("Started:    {start_time}");
        }
        if let Some(completion_time) = &s.completion_time {
            println!("Completed:  {completion_time}");
        }
        if let Some(message) = &s.message {
            println!("Message:    {message}");
        }
        for line in task_history_lines(s) {
            println!("{line}");
        }
    }
    println!();
    println!("Input:");
    println!("  Prompt:   {}", spec.input.prompt);
    if let Some(config_map) = &spec.input.config_map_ref {
        println!("  ConfigMap: {config_map}");
    }
    if let Some(timeout) = &spec.timeout {
        println!("  Timeout:  {timeout}");
    }

    Ok(())
}

fn task_history_lines(status: &AgentTaskStatus) -> Vec<String> {
    let mut lines = Vec::new();

    if let Some(history_ref) = status.history_ref.as_deref() {
        lines.push(format!("historyRef: {history_ref}"));
    }
    if let Some(last_run_cost) = status.last_run_cost {
        lines.push(format!("lastRunCost: {last_run_cost:.4}"));
    }
    if let Some(last_run_duration_secs) = status.last_run_duration_secs {
        lines.push(format!("lastRunDurationSecs: {last_run_duration_secs:.1}"));
    }
    if let Some(run_count) = status.run_count {
        lines.push(format!("runCount: {run_count}"));
    }

    lines
}
