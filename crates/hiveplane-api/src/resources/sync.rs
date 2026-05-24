use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::resources::types::{DesiredResource, ManagedResourceKind};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResourceDelta {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub company_id: Uuid,
    pub spec: Value,
    pub annotations: BTreeMap<String, String>,
    pub desired_revision: i64,
    pub deleted: bool,
}

impl From<DesiredResource> for DesiredResourceDelta {
    fn from(resource: DesiredResource) -> Self {
        Self {
            kind: resource.identity.kind,
            namespace: resource.identity.namespace,
            name: resource.identity.name,
            company_id: resource.company_id,
            spec: resource.spec,
            annotations: resource.annotations,
            desired_revision: resource.desired_revision,
            deleted: resource.deleted_at.is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredStateSyncResponse {
    pub next_revision: i64,
    pub items: Vec<DesiredResourceDelta>,
}

impl DesiredStateSyncResponse {
    pub fn from_resources(after_revision: i64, resources: Vec<DesiredResource>) -> Self {
        let next_revision = resources
            .iter()
            .map(|resource| resource.desired_revision)
            .max()
            .unwrap_or(after_revision);

        Self {
            next_revision,
            items: resources
                .into_iter()
                .map(DesiredResourceDelta::from)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncReportRequest {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub desired_revision: i64,
    pub status: SyncReportStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncReportStatus {
    Applied,
    Failed,
}
