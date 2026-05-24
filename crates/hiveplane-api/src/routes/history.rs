use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use serde::Deserialize;

use crate::{
    auth::current_owner::CurrentOwner, db::repo::RepoError, error::ApiError,
    read_models::TaskExecutionSummaryCollection, state::AppState,
};

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;

#[derive(Debug, Deserialize)]
struct HistoryQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct TaskPath {
    namespace: String,
    name: String,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/tasks/history/recent", get(list_recent_history))
        .route("/tasks/{namespace}/{name}/history", get(list_task_history))
}

async fn list_recent_history(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<TaskExecutionSummaryCollection>, ApiError> {
    let limit = normalized_limit(query.limit)?;
    let items = state
        .db
        .list_recent_task_execution_summaries(current_owner.company_id, limit)
        .await
        .map_err(map_repo_error)?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(TaskExecutionSummaryCollection::new(items)))
}

async fn list_task_history(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<TaskPath>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<TaskExecutionSummaryCollection>, ApiError> {
    let namespace = trim_non_empty(path.namespace, "namespace")?;
    let task_name = trim_non_empty(path.name, "name")?;
    let limit = normalized_limit(query.limit)?;
    let items = state
        .db
        .list_task_execution_summaries_for_task(
            current_owner.company_id,
            &namespace,
            &task_name,
            limit,
        )
        .await
        .map_err(map_repo_error)?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(TaskExecutionSummaryCollection::new(items)))
}

fn normalized_limit(limit: Option<usize>) -> Result<usize, ApiError> {
    match limit.unwrap_or(DEFAULT_LIMIT) {
        0 => Err(ApiError::BadRequest(
            "limit must be greater than 0".to_string(),
        )),
        value => Ok(value.min(MAX_LIMIT)),
    }
}

fn trim_non_empty(value: String, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(format!("{field} must not be empty")));
    }

    Ok(trimmed.to_string())
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
