use std::{collections::BTreeMap, fmt, io, str::FromStr};

pub use hiveplane_core::types::managed_resource::ManagedResourceKind;
use hiveplane_core::types::{agent::AgentSpec, task::AgentTaskSpec};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{
    Decode, Postgres, Type,
    error::BoxDynError,
    postgres::{PgTypeInfo, PgValueRef},
};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesiredResourceSyncState {
    Pending,
    Applied,
    Failed,
}

impl DesiredResourceSyncState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Applied => "applied",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for DesiredResourceSyncState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DesiredResourceSyncState {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "applied" => Ok(Self::Applied),
            "failed" => Ok(Self::Failed),
            _ => Err(format!("unsupported desired resource sync state `{value}`")),
        }
    }
}

impl Type<Postgres> for DesiredResourceSyncState {
    fn type_info() -> PgTypeInfo {
        <String as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <String as Type<Postgres>>::compatible(ty)
    }
}

impl<'r> Decode<'r, Postgres> for DesiredResourceSyncState {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let raw = <String as Decode<Postgres>>::decode(value)?;
        DesiredResourceSyncState::from_str(&raw).map_err(invalid_data_error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ManagedResourceIdentity {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
}

impl ManagedResourceIdentity {
    pub fn new(
        kind: ManagedResourceKind,
        namespace: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            namespace: namespace.into(),
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResourceInput {
    pub identity: ManagedResourceIdentity,
    pub spec: Value,
    pub annotations: BTreeMap<String, String>,
}

impl DesiredResourceInput {
    pub fn new(identity: ManagedResourceIdentity, spec: Value) -> Self {
        Self {
            identity,
            spec,
            annotations: BTreeMap::new(),
        }
    }

    pub fn with_annotations(
        identity: ManagedResourceIdentity,
        spec: Value,
        annotations: BTreeMap<String, String>,
    ) -> Self {
        Self {
            identity,
            spec,
            annotations,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResource {
    pub company_id: Uuid,
    pub identity: ManagedResourceIdentity,
    pub spec: Value,
    pub annotations: BTreeMap<String, String>,
    pub desired_revision: i64,
    pub sync_state: DesiredResourceSyncState,
    pub last_synced_revision: Option<i64>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_synced_at: Option<OffsetDateTime>,
    pub last_sync_error: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub deleted_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl DesiredResource {
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResourceResponse {
    pub kind: ManagedResourceKind,
    pub namespace: String,
    pub name: String,
    pub spec: Value,
    pub desired_revision: i64,
    pub sync_state: DesiredResourceSyncState,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_synced_at: Option<OffsetDateTime>,
    pub last_sync_error: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub deleted_at: Option<OffsetDateTime>,
}

impl From<DesiredResource> for DesiredResourceResponse {
    fn from(resource: DesiredResource) -> Self {
        Self {
            kind: resource.identity.kind,
            namespace: resource.identity.namespace,
            name: resource.identity.name,
            spec: resource.spec,
            desired_revision: resource.desired_revision,
            sync_state: resource.sync_state,
            last_synced_at: resource.last_synced_at,
            last_sync_error: resource.last_sync_error,
            deleted_at: resource.deleted_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesiredResourceCollectionResponse {
    pub items: Vec<DesiredResourceResponse>,
}

impl DesiredResourceCollectionResponse {
    pub fn new(items: Vec<DesiredResourceResponse>) -> Self {
        Self { items }
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ManagedResourceSpec {
    Agent(AgentSpec),
    AgentTask(AgentTaskSpec),
}

impl ManagedResourceSpec {
    pub fn kind(&self) -> ManagedResourceKind {
        match self {
            Self::Agent(_) => ManagedResourceKind::Agent,
            Self::AgentTask(_) => ManagedResourceKind::AgentTask,
        }
    }

    pub fn into_json(self) -> Result<Value, serde_json::Error> {
        match self {
            Self::Agent(spec) => serde_json::to_value(spec),
            Self::AgentTask(spec) => serde_json::to_value(spec),
        }
    }
}

fn invalid_data_error(message: String) -> BoxDynError {
    Box::new(io::Error::new(io::ErrorKind::InvalidData, message))
}
