use std::collections::BTreeMap;

use hiveplane_core::types::{agent::Agent, task::AgentTask};
use k8s_openapi::ResourceScope;
use kube::{
    Api, Client,
    api::{DeleteParams, Patch, PatchParams},
    core::NamespaceResourceScope,
};
use thiserror::Error;
use uuid::Uuid;

use super::client::{
    ControlPlaneClient, ControlPlaneClientError, DesiredResourceDelta, ManagedResourceKind,
    SyncReportRequest, SyncReportStatus,
};

const APPLY_MANAGER: &str = "hiveplane-operator";
const COMPANY_ID_LABEL: &str = "hiveplane.dev/company-id";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    pub next_revision: i64,
    pub attempted: usize,
    pub succeeded: usize,
    pub failed: usize,
}

#[derive(Debug, Error)]
pub enum DesiredStateSyncError {
    #[error("failed to fetch desired-state delta feed: {0}")]
    Fetch(#[source] ControlPlaneClientError),
    #[error(
        "failed to report sync result for {kind} {namespace}/{name} (company {company_id}) at revision {desired_revision}: {source}"
    )]
    Report {
        kind: ManagedResourceKind,
        namespace: String,
        name: String,
        company_id: Uuid,
        desired_revision: i64,
        #[source]
        source: ControlPlaneClientError,
    },
}

#[derive(Debug, Error)]
enum ApplyResourceError {
    #[error("failed to deserialize {kind} {namespace}/{name} desired spec: {source}")]
    Deserialize {
        kind: ManagedResourceKind,
        namespace: String,
        name: String,
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("failed to apply {kind} {namespace}/{name}: {source}")]
    Apply {
        kind: ManagedResourceKind,
        namespace: String,
        name: String,
        #[source]
        source: Box<kube::Error>,
    },
    #[error("failed to delete {kind} {namespace}/{name}: {source}")]
    Delete {
        kind: ManagedResourceKind,
        namespace: String,
        name: String,
        #[source]
        source: Box<kube::Error>,
    },
}

#[derive(Debug)]
enum SyncOperation {
    Apply(Box<TypedDesiredResource>),
    Delete(DesiredResourceIdentifier),
}

#[derive(Debug, Clone)]
struct DesiredResourceIdentifier {
    kind: ManagedResourceKind,
    namespace: String,
    name: String,
    company_id: Uuid,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum TypedDesiredResource {
    Agent(Agent),
    AgentTask(AgentTask),
}

impl DesiredResourceDelta {
    fn identity(&self) -> DesiredResourceIdentifier {
        DesiredResourceIdentifier {
            kind: self.kind,
            namespace: self.namespace.clone(),
            name: self.name.clone(),
            company_id: self.company_id,
        }
    }
}

impl DesiredResourceIdentifier {
    fn report_applied(&self, desired_revision: i64) -> SyncReportRequest {
        SyncReportRequest {
            kind: self.kind,
            namespace: self.namespace.clone(),
            name: self.name.clone(),
            desired_revision,
            status: SyncReportStatus::Applied,
            error: None,
        }
    }

    fn report_failed(&self, desired_revision: i64, error: String) -> SyncReportRequest {
        SyncReportRequest {
            kind: self.kind,
            namespace: self.namespace.clone(),
            name: self.name.clone(),
            desired_revision,
            status: SyncReportStatus::Failed,
            error: Some(error),
        }
    }
}

impl TypedDesiredResource {
    fn from_delta(delta: &DesiredResourceDelta) -> Result<Self, ApplyResourceError> {
        match delta.kind {
            ManagedResourceKind::Agent => {
                deserialize_resource(delta, Agent::new).map(TypedDesiredResource::Agent)
            }
            ManagedResourceKind::AgentTask => {
                deserialize_resource(delta, AgentTask::new).map(TypedDesiredResource::AgentTask)
            }
        }
    }

    async fn apply(&self, client: &Client) -> Result<(), ApplyResourceError> {
        let patch_params = PatchParams::apply(APPLY_MANAGER).force();
        match self {
            Self::Agent(resource) => {
                apply_resource(client, resource, &patch_params, ManagedResourceKind::Agent).await
            }
            Self::AgentTask(resource) => {
                apply_resource(
                    client,
                    resource,
                    &patch_params,
                    ManagedResourceKind::AgentTask,
                )
                .await
            }
        }
    }
}

impl SyncOperation {
    fn from_delta(delta: &DesiredResourceDelta) -> Result<Self, ApplyResourceError> {
        if delta.deleted {
            Ok(Self::Delete(delta.identity()))
        } else {
            Ok(Self::Apply(Box::new(TypedDesiredResource::from_delta(
                delta,
            )?)))
        }
    }

    async fn execute(&self, client: &Client) -> Result<(), ApplyResourceError> {
        match self {
            Self::Apply(resource) => resource.apply(client).await,
            Self::Delete(identity) => delete_resource(client, identity).await,
        }
    }
}

pub async fn sync_once(
    kube_client: Client,
    control_plane: &ControlPlaneClient,
    after_revision: i64,
) -> Result<SyncOutcome, DesiredStateSyncError> {
    let response = control_plane
        .fetch_desired_state(after_revision)
        .await
        .map_err(DesiredStateSyncError::Fetch)?;
    let attempted = response.items.len();

    if attempted == 0 {
        return Ok(SyncOutcome {
            next_revision: response.next_revision,
            attempted,
            succeeded: 0,
            failed: 0,
        });
    }

    let mut succeeded = 0usize;
    let mut failed = 0usize;

    for delta in response.items {
        let identity = delta.identity();
        let desired_revision = delta.desired_revision;
        let operation = SyncOperation::from_delta(&delta);

        match operation {
            Ok(operation) => match operation.execute(&kube_client).await {
                Ok(()) => {
                    control_plane
                        .report_sync_result(&identity.report_applied(desired_revision))
                        .await
                        .map_err(|source| DesiredStateSyncError::Report {
                            kind: identity.kind,
                            namespace: identity.namespace.clone(),
                            name: identity.name.clone(),
                            company_id: identity.company_id,
                            desired_revision,
                            source,
                        })?;
                    succeeded += 1;
                }
                Err(error) => {
                    control_plane
                        .report_sync_result(
                            &identity.report_failed(desired_revision, error.to_string()),
                        )
                        .await
                        .map_err(|source| DesiredStateSyncError::Report {
                            kind: identity.kind,
                            namespace: identity.namespace.clone(),
                            name: identity.name.clone(),
                            company_id: identity.company_id,
                            desired_revision,
                            source,
                        })?;
                    failed += 1;
                }
            },
            Err(error) => {
                control_plane
                    .report_sync_result(
                        &identity.report_failed(desired_revision, error.to_string()),
                    )
                    .await
                    .map_err(|source| DesiredStateSyncError::Report {
                        kind: identity.kind,
                        namespace: identity.namespace.clone(),
                        name: identity.name.clone(),
                        company_id: identity.company_id,
                        desired_revision,
                        source,
                    })?;
                failed += 1;
            }
        }
    }

    Ok(SyncOutcome {
        next_revision: if failed == 0 {
            response.next_revision
        } else {
            after_revision
        },
        attempted,
        succeeded,
        failed,
    })
}

fn deserialize_resource<Spec, Resource, F>(
    delta: &DesiredResourceDelta,
    constructor: F,
) -> Result<Resource, ApplyResourceError>
where
    Spec: for<'de> serde::Deserialize<'de>,
    Resource: kube::Resource<DynamicType = ()>,
    F: FnOnce(&str, Spec) -> Resource,
{
    let spec: Spec = serde_json::from_value(delta.spec.clone()).map_err(|source| {
        ApplyResourceError::Deserialize {
            kind: delta.kind,
            namespace: delta.namespace.clone(),
            name: delta.name.clone(),
            source: Box::new(source),
        }
    })?;
    let mut resource = constructor(&delta.name, spec);
    let meta = resource.meta_mut();
    meta.namespace = Some(delta.namespace.clone());
    if !delta.annotations.is_empty() {
        meta.annotations = Some(delta.annotations.clone());
    }
    meta.labels
        .get_or_insert_with(BTreeMap::new)
        .insert(COMPANY_ID_LABEL.to_string(), delta.company_id.to_string());
    Ok(resource)
}

fn identity_from_resource<K>(kind: ManagedResourceKind, resource: &K) -> DesiredResourceIdentifier
where
    K: kube::Resource,
{
    let company_id = resource
        .meta()
        .labels
        .as_ref()
        .and_then(|l| l.get(COMPANY_ID_LABEL))
        .and_then(|s| Uuid::parse_str(s).ok())
        .unwrap_or_else(Uuid::nil);
    DesiredResourceIdentifier {
        kind,
        namespace: resource.meta().namespace.clone().unwrap_or_default(),
        name: resource.meta().name.clone().unwrap_or_default(),
        company_id,
    }
}

async fn apply_resource<K>(
    client: &Client,
    resource: &K,
    patch_params: &PatchParams,
    kind: ManagedResourceKind,
) -> Result<(), ApplyResourceError>
where
    K: Clone
        + serde::Serialize
        + serde::de::DeserializeOwned
        + std::fmt::Debug
        + kube::Resource<DynamicType = (), Scope = NamespaceResourceScope>,
    <K as kube::Resource>::Scope: ResourceScope,
{
    let identity = identity_from_resource(kind, resource);
    let api: Api<K> = Api::namespaced(client.clone(), &identity.namespace);
    api.patch(&identity.name, patch_params, &Patch::Apply(resource))
        .await
        .map(|_| ())
        .map_err(|source| ApplyResourceError::Apply {
            kind: identity.kind,
            namespace: identity.namespace,
            name: identity.name,
            source: Box::new(source),
        })
}

async fn delete_resource(
    client: &Client,
    identity: &DesiredResourceIdentifier,
) -> Result<(), ApplyResourceError> {
    match identity.kind {
        ManagedResourceKind::Agent => delete_typed_resource::<Agent>(client, identity).await,
        ManagedResourceKind::AgentTask => {
            delete_typed_resource::<AgentTask>(client, identity).await
        }
    }
}

async fn delete_typed_resource<K>(
    client: &Client,
    identity: &DesiredResourceIdentifier,
) -> Result<(), ApplyResourceError>
where
    K: Clone
        + serde::de::DeserializeOwned
        + std::fmt::Debug
        + kube::Resource<DynamicType = (), Scope = NamespaceResourceScope>,
    <K as kube::Resource>::Scope: ResourceScope,
{
    let api: Api<K> = Api::namespaced(client.clone(), &identity.namespace);
    match api.delete(&identity.name, &DeleteParams::default()).await {
        Ok(_) => Ok(()),
        Err(kube::Error::Api(error)) if error.code == 404 => Ok(()),
        Err(source) => Err(ApplyResourceError::Delete {
            kind: identity.kind,
            namespace: identity.namespace.clone(),
            name: identity.name.clone(),
            source: Box::new(source),
        }),
    }
}

#[cfg(test)]
#[path = "sync_test.rs"]
mod tests;
