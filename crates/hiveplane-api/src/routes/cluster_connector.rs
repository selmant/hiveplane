use std::sync::Arc;

use axum::{Json, Router, extract::State, routing::post};
use hiveplane_core::types::runtime_report::RbacPreflightReport;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::cluster::{ClusterCredentialKind, CurrentCluster, CurrentClusterRegistration},
    bootstrap::{ConnectorHeartbeatPayload, ConnectorRegistrationPayload},
    db::{models::ClusterConnection, repo::RepoError},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct RegisterClusterRequest {
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartbeatClusterRequest {
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
    #[serde(default)]
    pub rbac_preflight_report: Option<RbacPreflightReport>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ClusterConnectorResponse {
    pub cluster_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster_credential: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub registered_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_heartbeat_at: Option<OffsetDateTime>,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

impl From<ClusterConnection> for ClusterConnectorResponse {
    fn from(connection: ClusterConnection) -> Self {
        Self {
            cluster_id: connection.cluster_id,
            cluster_name: connection.cluster_name,
            namespace: connection.namespace,
            helm_release_name: connection.helm_release_name,
            cluster_credential: None,
            registered_at: connection.registered_at,
            last_heartbeat_at: connection.last_heartbeat_at,
            kubernetes_version: connection.kubernetes_version,
            operator_version: connection.operator_version,
        }
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/cluster/register", post(register_cluster))
        .route("/cluster/heartbeat", post(heartbeat_cluster))
}

pub async fn register_cluster(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentClusterRegistration,
    Json(request): Json<RegisterClusterRequest>,
) -> Result<Json<ClusterConnectorResponse>, ApiError> {
    let cluster_name = request.cluster_name.trim();
    let namespace = request.namespace.trim();
    let helm_release_name = request.helm_release_name.trim();
    if cluster_name.is_empty() || namespace.is_empty() || helm_release_name.is_empty() {
        return Err(ApiError::BadRequest(
            "cluster_name, namespace, and helm_release_name must not be empty".to_string(),
        ));
    }

    let issued_cluster_credential = matches!(
        current_cluster.credential_kind(),
        ClusterCredentialKind::Bootstrap
    )
    .then(|| format!("hp-cluster-{}", Uuid::new_v4().simple()));

    let Some(connection) = state
        .db
        .record_cluster_registration(
            current_cluster.cluster_id,
            cluster_name.to_string(),
            ConnectorRegistrationPayload {
                namespace: namespace.to_string(),
                helm_release_name: helm_release_name.to_string(),
                kubernetes_version: request.kubernetes_version,
                operator_version: request.operator_version,
            },
            issued_cluster_credential.as_deref(),
        )
        .await
        .map_err(map_repo_error)?
    else {
        return Err(ApiError::Unauthorized);
    };

    let mut response = ClusterConnectorResponse::from(connection);
    response.cluster_credential = issued_cluster_credential;

    Ok(Json(response))
}

pub async fn heartbeat_cluster(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Json(request): Json<HeartbeatClusterRequest>,
) -> Result<Json<ClusterConnectorResponse>, ApiError> {
    let Some(connection) = state
        .db
        .record_cluster_heartbeat(
            current_cluster.cluster_id,
            ConnectorHeartbeatPayload {
                kubernetes_version: request.kubernetes_version,
                operator_version: request.operator_version,
            },
        )
        .await
        .map_err(map_repo_error)?
    else {
        return Err(ApiError::Unauthorized);
    };

    if let Some(report) = request.rbac_preflight_report.as_ref() {
        let stored = state
            .db
            .record_cluster_rbac_preflight_report(current_cluster.cluster_id, report)
            .await
            .map_err(map_repo_error)?;
        if !stored {
            return Err(ApiError::Unauthorized);
        }
    }

    Ok(Json(connection.into()))
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
