use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::post,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::current_owner::CurrentOwner,
    bootstrap::{ClusterInstallConfig, GeneratedBundleMetadata, bundle::create_bundle_archive},
    db::{
        models::{ClusterInstallInput, Company},
        repo::RepoError,
    },
    error::ApiError,
    state::AppState,
};

const DEFAULT_NAMESPACE: &str = "hiveplane";
const DEFAULT_RELEASE_NAME: &str = "hiveplane";
const DOWNLOAD_PATH: &str = "/v1/bootstrap/bundle/download";

#[derive(Debug, Serialize)]
pub struct BootstrapBundleResponse {
    pub cluster_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub archive_name: String,
    pub chart_directory: String,
    pub values_file_name: String,
    pub install_readme_name: String,
    pub download_path: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct BootstrapBundleRequest {
    pub cluster_name: Option<String>,
    pub namespace: Option<String>,
    pub helm_release_name: Option<String>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/bootstrap/bundle", post(create_bootstrap_bundle))
        .route(
            "/bootstrap/bundle/download",
            post(download_bootstrap_bundle),
        )
}

pub async fn create_bootstrap_bundle(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(request): Json<BootstrapBundleRequest>,
) -> Result<Json<BootstrapBundleResponse>, ApiError> {
    let company = owner_company(&state, current_owner.company_id).await?;
    let install = requested_install_input(&company, request)?;
    let install = state
        .db
        .create_or_update_cluster_install_metadata(company.id, install)
        .await
        .map_err(map_repo_error)?;
    let install_config = ClusterInstallConfig::from_install(&install, state.config.as_ref());
    let metadata = bundle_metadata(&install_config)?;

    Ok(Json(BootstrapBundleResponse {
        cluster_id: install.cluster_id,
        cluster_name: install.cluster_name,
        namespace: install.namespace,
        helm_release_name: install.helm_release_name,
        archive_name: metadata.archive_name,
        chart_directory: metadata.chart_directory.display().to_string(),
        values_file_name: metadata.values_file_name,
        install_readme_name: metadata.install_readme_name,
        download_path: DOWNLOAD_PATH.to_string(),
    }))
}

pub async fn download_bootstrap_bundle(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Response, ApiError> {
    let company = owner_company(&state, current_owner.company_id).await?;
    let install = state
        .db
        .owner_cluster_status(company.id)
        .await
        .map_err(map_repo_error)?
        .map(|status| ClusterInstallInput {
            cluster_name: status.cluster.cluster_name,
            namespace: status.cluster.namespace,
            helm_release_name: status.cluster.helm_release_name,
        })
        .unwrap_or_else(|| default_install_input(&company));
    let issued_bundle = issue_bundle(&state, &company, install).await?;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/gzip")
        .header(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&format!(
                "attachment; filename=\"{}\"",
                issued_bundle.bundle.metadata.archive_name
            ))
            .map_err(|_| ApiError::Internal)?,
        )
        .body(Body::from(issued_bundle.bundle.archive_bytes))
        .map_err(|_| ApiError::Internal)
}

struct IssuedBundle {
    bundle: crate::bootstrap::bundle::BootstrapBundle,
}

fn bundle_metadata(
    install_config: &ClusterInstallConfig,
) -> Result<GeneratedBundleMetadata, ApiError> {
    let chart_directory_name = install_config
        .bootstrap_chart_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or(ApiError::Internal)?;

    Ok(GeneratedBundleMetadata {
        archive_name: format!("hiveplane-bootstrap-{}.tar.gz", install_config.cluster_id),
        chart_directory: chart_directory_name.into(),
        values_file_name: "values.generated.yaml".to_string(),
        install_readme_name: "README.md".to_string(),
    })
}

async fn owner_company(state: &Arc<AppState>, company_id: Uuid) -> Result<Company, ApiError> {
    state
        .db
        .current_company(company_id)
        .await
        .map_err(map_repo_error)?
        .ok_or(ApiError::Unauthorized)
}

fn default_install_input(company: &Company) -> ClusterInstallInput {
    ClusterInstallInput {
        cluster_name: format!("{}-cluster", company.slug),
        namespace: DEFAULT_NAMESPACE.to_string(),
        helm_release_name: DEFAULT_RELEASE_NAME.to_string(),
    }
}

fn requested_install_input(
    company: &Company,
    request: BootstrapBundleRequest,
) -> Result<ClusterInstallInput, ApiError> {
    let defaults = default_install_input(company);

    Ok(ClusterInstallInput {
        cluster_name: trim_or_default(request.cluster_name, defaults.cluster_name, "cluster_name")?,
        namespace: trim_or_default(request.namespace, defaults.namespace, "namespace")?,
        helm_release_name: trim_or_default(
            request.helm_release_name,
            defaults.helm_release_name,
            "helm_release_name",
        )?,
    })
}

fn trim_or_default(
    value: Option<String>,
    default: String,
    field: &'static str,
) -> Result<String, ApiError> {
    match value {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Err(ApiError::BadRequest(format!("{field} must not be empty")))
            } else {
                Ok(trimmed.to_string())
            }
        }
        None => Ok(default),
    }
}

async fn issue_bundle(
    state: &Arc<AppState>,
    company: &Company,
    install: ClusterInstallInput,
) -> Result<IssuedBundle, ApiError> {
    let raw_credential = format!("hp-bootstrap-{}", Uuid::new_v4().simple());
    let install = state
        .db
        .create_or_rotate_cluster_install(company.id, install, &raw_credential)
        .await
        .map_err(map_repo_error)?;
    let install_config = ClusterInstallConfig::from_install(&install, state.config.as_ref());
    let heartbeat_grace_secs = state.config.heartbeat_grace_secs;
    let bundle = tokio::task::spawn_blocking(move || {
        create_bundle_archive(&install_config, &raw_credential, heartbeat_grace_secs)
    })
    .await
    .map_err(|_| ApiError::Internal)?
    .map_err(|_| ApiError::Internal)?;

    Ok(IssuedBundle { bundle })
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(message) => ApiError::Conflict(message.to_string()),
        RepoError::Credential(_) | RepoError::Serialization(_) | RepoError::Sqlx(_) => {
            ApiError::Internal
        }
    }
}
