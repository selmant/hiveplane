use std::{ops::Deref, sync::Arc};

use axum::{
    extract::{FromRef, FromRequestParts, State},
    http::request::Parts,
};
use uuid::Uuid;

use crate::{
    db::{models::AuthenticatedCluster, repo::RepoError},
    error::ApiError,
    state::AppState,
};

pub const CLUSTER_ID_HEADER: &str = "x-hiveplane-cluster-id";
pub const CLUSTER_CREDENTIAL_HEADER: &str = "x-hiveplane-cluster-credential";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterCredentialKind {
    Bootstrap,
    SteadyState,
}

/// Authenticated machine identity for connector-owned cluster routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentCluster {
    cluster: AuthenticatedCluster,
}

impl CurrentCluster {
    pub fn into_inner(self) -> AuthenticatedCluster {
        self.cluster
    }
}

impl Deref for CurrentCluster {
    type Target = AuthenticatedCluster;

    fn deref(&self) -> &Self::Target {
        &self.cluster
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentClusterRegistration {
    cluster: AuthenticatedCluster,
    credential_kind: ClusterCredentialKind,
}

impl CurrentClusterRegistration {
    pub fn credential_kind(&self) -> ClusterCredentialKind {
        self.credential_kind
    }
}

impl Deref for CurrentClusterRegistration {
    type Target = AuthenticatedCluster;

    fn deref(&self) -> &Self::Target {
        &self.cluster
    }
}

impl<S> FromRequestParts<S> for CurrentCluster
where
    Arc<AppState>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let State(app_state) = State::<Arc<AppState>>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::Internal)?;

        let cluster_id = request_header(parts, CLUSTER_ID_HEADER)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or(ApiError::Unauthorized)?;
        let raw_credential =
            request_header(parts, CLUSTER_CREDENTIAL_HEADER).ok_or(ApiError::Unauthorized)?;

        let Some(cluster) = app_state
            .db
            .authenticate_cluster_credential(cluster_id, raw_credential)
            .await
            .map_err(map_repo_error)?
        else {
            return Err(ApiError::Unauthorized);
        };

        Ok(Self { cluster })
    }
}

impl<S> FromRequestParts<S> for CurrentClusterRegistration
where
    Arc<AppState>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let State(app_state) = State::<Arc<AppState>>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::Internal)?;

        let cluster_id = request_header(parts, CLUSTER_ID_HEADER)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or(ApiError::Unauthorized)?;
        let raw_credential =
            request_header(parts, CLUSTER_CREDENTIAL_HEADER).ok_or(ApiError::Unauthorized)?;

        if let Some(cluster) = app_state
            .db
            .authenticate_cluster_credential(cluster_id, raw_credential)
            .await
            .map_err(map_repo_error)?
        {
            return Ok(Self {
                cluster,
                credential_kind: ClusterCredentialKind::SteadyState,
            });
        }

        if let Some(cluster) = app_state
            .db
            .authenticate_bootstrap_cluster_credential(cluster_id, raw_credential)
            .await
            .map_err(map_repo_error)?
        {
            return Ok(Self {
                cluster,
                credential_kind: ClusterCredentialKind::Bootstrap,
            });
        }

        Err(ApiError::Unauthorized)
    }
}

fn request_header<'a>(parts: &'a Parts, name: &str) -> Option<&'a str> {
    let value = parts.headers.get(name)?.to_str().ok()?.trim();
    (!value.is_empty()).then_some(value)
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
