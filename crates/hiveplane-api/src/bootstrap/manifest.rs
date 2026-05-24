use hiveplane_core::{
    Agent, AgentTask,
    types::{agent::AgentSpec, task::AgentTaskSpec},
};
use serde_json::Value;
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct ManifestRenderInput {
    pub kind: String,
    pub name: String,
    pub namespace: String,
    pub spec: Value,
    pub annotations: BTreeMap<String, String>,
}

#[derive(Debug, Error)]
pub enum ManifestRenderError {
    #[error("unsupported managed resource kind `{0}`; supported kinds: Agent, AgentTask")]
    UnsupportedKind(String),
    #[error("invalid {kind} spec: {message}")]
    InvalidSpec { kind: &'static str, message: String },
    #[error("failed to serialize manifest yaml: {0}")]
    Serialize(#[from] serde_yaml::Error),
}

pub fn render_managed_resource_yaml(
    input: ManifestRenderInput,
) -> Result<String, ManifestRenderError> {
    match input.kind.as_str() {
        "Agent" => render_agent(input),
        "AgentTask" => render_agent_task(input),
        other => Err(ManifestRenderError::UnsupportedKind(other.to_string())),
    }
}

fn render_agent(input: ManifestRenderInput) -> Result<String, ManifestRenderError> {
    let spec: AgentSpec = deserialize_spec("Agent", input.spec)?;
    let mut resource = Agent::new(&input.name, spec);
    resource.metadata.namespace = Some(input.namespace);
    if !input.annotations.is_empty() {
        resource.metadata.annotations = Some(input.annotations);
    }
    serde_yaml::to_string(&resource).map_err(ManifestRenderError::from)
}

fn render_agent_task(input: ManifestRenderInput) -> Result<String, ManifestRenderError> {
    let spec: AgentTaskSpec = deserialize_spec("AgentTask", input.spec)?;
    let mut resource = AgentTask::new(&input.name, spec);
    resource.metadata.namespace = Some(input.namespace);
    if !input.annotations.is_empty() {
        resource.metadata.annotations = Some(input.annotations);
    }
    serde_yaml::to_string(&resource).map_err(ManifestRenderError::from)
}

fn deserialize_spec<T: serde::de::DeserializeOwned>(
    kind: &'static str,
    spec: Value,
) -> Result<T, ManifestRenderError> {
    serde_json::from_value(spec).map_err(|error| ManifestRenderError::InvalidSpec {
        kind,
        message: error.to_string(),
    })
}
