use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::current_owner::CurrentOwner,
    db::{models::Company, repo::RepoError},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CompanyResponse {
    pub id: Uuid,
    pub display_name: String,
    pub slug: String,
}

impl From<Company> for CompanyResponse {
    fn from(company: Company) -> Self {
        Self {
            id: company.id,
            display_name: company.display_name,
            slug: company.slug,
        }
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // GET /v1/companies/current
        .route("/companies/current", get(current_company))
        // GET /v1/companies/:company_id
        .route("/companies/{company_id}", get(company_by_id))
}

pub async fn current_company(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<CompanyResponse>, ApiError> {
    let Some(company) = state
        .db
        .current_company(current_owner.company_id)
        .await
        .map_err(map_repo_read_error)?
    else {
        return Err(ApiError::Unauthorized);
    };

    Ok(Json(company.into()))
}

pub async fn company_by_id(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(company_id): Path<Uuid>,
) -> Result<Json<CompanyResponse>, ApiError> {
    let Some(company) = state
        .db
        .company_by_id(current_owner.company_id, company_id)
        .await
        .map_err(map_repo_read_error)?
    else {
        return Err(ApiError::NotFound);
    };

    Ok(Json(company.into()))
}

fn map_repo_read_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
