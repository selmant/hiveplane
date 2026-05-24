use std::{collections::BTreeMap, sync::Arc};

use axum::{Json, Router, extract::State, routing::post};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    auth::current_owner::CurrentOwner,
    bootstrap::manifest::{ManifestRenderError, ManifestRenderInput, render_managed_resource_yaml},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct RenderManifestRequest {
    pub kind: String,
    pub name: String,
    pub namespace: String,
    pub spec: Value,
}

#[derive(Debug, Serialize)]
pub struct RenderManifestResponse {
    pub kind: String,
    pub name: String,
    pub namespace: String,
    pub yaml: String,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/manifests/render", post(render_manifest))
}

pub async fn render_manifest(
    State(_state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(request): Json<RenderManifestRequest>,
) -> Result<Json<RenderManifestResponse>, ApiError> {
    let kind = trim_non_empty(&request.kind, "kind")?;
    let name = trim_non_empty(&request.name, "name")?;
    let namespace = trim_non_empty(&request.namespace, "namespace")?;
    let yaml = render_managed_resource_yaml(ManifestRenderInput {
        kind: kind.clone(),
        name: name.clone(),
        namespace: namespace.clone(),
        spec: request.spec,
        annotations: render_annotations(&kind, &current_owner),
    })
    .map_err(map_render_error)?;

    Ok(Json(RenderManifestResponse {
        kind,
        name,
        namespace,
        yaml,
    }))
}

fn render_annotations(kind: &str, current_owner: &CurrentOwner) -> BTreeMap<String, String> {
    let mut annotations = BTreeMap::new();
    if kind == "AgentTask" {
        annotations.insert(
            "hiveplane.dev/requested-by".to_string(),
            current_owner.email.clone(),
        );
    }
    annotations
}

fn trim_non_empty(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(format!("{field} must not be empty")));
    }

    Ok(trimmed.to_string())
}

fn map_render_error(error: ManifestRenderError) -> ApiError {
    match error {
        ManifestRenderError::UnsupportedKind(_) | ManifestRenderError::InvalidSpec { .. } => {
            ApiError::BadRequest(error.to_string())
        }
        ManifestRenderError::Serialize(_) => ApiError::Internal,
    }
}
