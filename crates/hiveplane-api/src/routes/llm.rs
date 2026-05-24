use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::current_owner::CurrentOwner,
    db::models::{LlmSecretRef, ModelProfile, NewLlmSecretRef, NewModelProfile},
    error::{ApiError, ValidationErrorDetail},
    state::AppState,
};

use super::resources::map_repo_error;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LlmSecretRefResponse {
    name: String,
    provider: String,
    namespace: String,
    secret_name: String,
    description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelProfileResponse {
    name: String,
    provider: String,
    model_name: String,
    default_secret_ref: Option<String>,
    description: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LlmSecretRefCollection {
    items: Vec<LlmSecretRefResponse>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelProfileCollection {
    items: Vec<ModelProfileResponse>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecretRefRequest {
    name: String,
    provider: String,
    namespace: String,
    secret_name: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelProfileRequest {
    name: String,
    provider: String,
    model_name: String,
    #[serde(default)]
    default_secret_ref: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/llm/secret-refs",
            get(list_secret_refs).post(create_secret_ref),
        )
        .route(
            "/llm/secret-refs/{name}",
            get(get_secret_ref)
                .put(update_secret_ref)
                .delete(delete_secret_ref),
        )
        .route(
            "/llm/model-profiles",
            get(list_model_profiles).post(create_model_profile),
        )
        .route(
            "/llm/model-profiles/{name}",
            get(get_model_profile)
                .put(update_model_profile)
                .delete(delete_model_profile),
        )
}

async fn list_secret_refs(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<LlmSecretRefCollection>, ApiError> {
    let items = state
        .db
        .list_llm_secret_refs(current_owner.company_id)
        .await
        .map_err(map_repo_error)?
        .into_iter()
        .map(into_secret_ref_response)
        .collect();
    Ok(Json(LlmSecretRefCollection { items }))
}

async fn get_secret_ref(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
) -> Result<Json<LlmSecretRefResponse>, ApiError> {
    let item = state
        .db
        .llm_secret_ref_by_name(current_owner.company_id, name.trim())
        .await
        .map_err(map_repo_error)?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(into_secret_ref_response(item)))
}

async fn create_secret_ref(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(payload): Json<SecretRefRequest>,
) -> Result<(StatusCode, Json<LlmSecretRefResponse>), ApiError> {
    let created = upsert_secret_ref(state, current_owner.company_id, payload, None).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update_secret_ref(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
    Json(payload): Json<SecretRefRequest>,
) -> Result<Json<LlmSecretRefResponse>, ApiError> {
    let updated = upsert_secret_ref(state, current_owner.company_id, payload, Some(name)).await?;
    Ok(Json(updated))
}

async fn delete_secret_ref(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state
        .db
        .delete_llm_secret_ref(current_owner.company_id, name.trim())
        .await
        .map_err(map_repo_error)?;
    if !deleted {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn list_model_profiles(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<ModelProfileCollection>, ApiError> {
    let items = state
        .db
        .list_model_profiles(current_owner.company_id)
        .await
        .map_err(map_repo_error)?
        .into_iter()
        .map(into_model_profile_response)
        .collect();
    Ok(Json(ModelProfileCollection { items }))
}

async fn get_model_profile(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
) -> Result<Json<ModelProfileResponse>, ApiError> {
    let item = state
        .db
        .model_profile_by_name(current_owner.company_id, name.trim())
        .await
        .map_err(map_repo_error)?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(into_model_profile_response(item)))
}

async fn create_model_profile(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(payload): Json<ModelProfileRequest>,
) -> Result<(StatusCode, Json<ModelProfileResponse>), ApiError> {
    let created = upsert_model_profile(state, current_owner.company_id, payload, None).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update_model_profile(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
    Json(payload): Json<ModelProfileRequest>,
) -> Result<Json<ModelProfileResponse>, ApiError> {
    let updated =
        upsert_model_profile(state, current_owner.company_id, payload, Some(name)).await?;
    Ok(Json(updated))
}

async fn delete_model_profile(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state
        .db
        .delete_model_profile(current_owner.company_id, name.trim())
        .await
        .map_err(map_repo_error)?;
    if !deleted {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn upsert_secret_ref(
    state: Arc<AppState>,
    company_id: uuid::Uuid,
    payload: SecretRefRequest,
    expected_name: Option<String>,
) -> Result<LlmSecretRefResponse, ApiError> {
    let input = validate_secret_ref_request(payload, expected_name)?;
    let item = state
        .db
        .upsert_llm_secret_ref(company_id, input)
        .await
        .map_err(map_repo_error)?;
    Ok(into_secret_ref_response(item))
}

async fn upsert_model_profile(
    state: Arc<AppState>,
    company_id: uuid::Uuid,
    payload: ModelProfileRequest,
    expected_name: Option<String>,
) -> Result<ModelProfileResponse, ApiError> {
    let input = validate_model_profile_request(payload, expected_name)?;
    if let Some(secret_ref) = input.default_secret_ref.as_ref() {
        let exists = state
            .db
            .llm_secret_ref_by_name(company_id, secret_ref)
            .await
            .map_err(map_repo_error)?
            .is_some();
        if !exists {
            return Err(ApiError::validation(
                "invalid model profile",
                vec![ValidationErrorDetail::new(
                    "defaultSecretRef",
                    "referenced secret ref was not found",
                )],
            ));
        }
    }
    let item = state
        .db
        .upsert_model_profile(company_id, input)
        .await
        .map_err(map_repo_error)?;
    Ok(into_model_profile_response(item))
}

fn validate_secret_ref_request(
    payload: SecretRefRequest,
    expected_name: Option<String>,
) -> Result<NewLlmSecretRef, ApiError> {
    let name = trim_non_empty(payload.name, "name")?;
    if let Some(expected_name) = expected_name
        && name != expected_name.trim()
    {
        return Err(ApiError::BadRequest(
            "path name must match payload name".to_string(),
        ));
    }
    Ok(NewLlmSecretRef {
        name,
        provider: trim_non_empty(payload.provider, "provider")?,
        namespace: trim_non_empty(payload.namespace, "namespace")?,
        secret_name: trim_non_empty(payload.secret_name, "secretName")?,
        description: payload.description.and_then(trimmed_option),
    })
}

fn validate_model_profile_request(
    payload: ModelProfileRequest,
    expected_name: Option<String>,
) -> Result<NewModelProfile, ApiError> {
    let name = trim_non_empty(payload.name, "name")?;
    if let Some(expected_name) = expected_name
        && name != expected_name.trim()
    {
        return Err(ApiError::BadRequest(
            "path name must match payload name".to_string(),
        ));
    }
    Ok(NewModelProfile {
        name,
        provider: trim_non_empty(payload.provider, "provider")?,
        model_name: trim_non_empty(payload.model_name, "modelName")?,
        default_secret_ref: payload.default_secret_ref.and_then(trimmed_option),
        description: payload.description.and_then(trimmed_option),
    })
}

fn into_secret_ref_response(item: LlmSecretRef) -> LlmSecretRefResponse {
    LlmSecretRefResponse {
        name: item.name,
        provider: item.provider,
        namespace: item.namespace,
        secret_name: item.secret_name,
        description: item.description,
    }
}

fn into_model_profile_response(item: ModelProfile) -> ModelProfileResponse {
    ModelProfileResponse {
        name: item.name,
        provider: item.provider,
        model_name: item.model_name,
        default_secret_ref: item.default_secret_ref,
        description: item.description,
    }
}

fn trim_non_empty(value: String, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation(
            "invalid LLM catalog request",
            vec![ValidationErrorDetail::new(
                field,
                format!("{field} must not be empty"),
            )],
        ));
    }
    Ok(trimmed.to_string())
}

fn trimmed_option(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
