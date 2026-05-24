use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::Deserialize;

use crate::{
    auth::current_owner::CurrentOwner,
    db::repo::RepoError,
    error::{ApiError, ValidationErrorDetail},
    read_models::AuditEventCollection,
    state::AppState,
};

const DEFAULT_LIMIT: usize = 100;
const MAX_LIMIT: usize = 500;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuditQuery {
    limit: Option<usize>,
    event_type: Option<String>,
    actor_type: Option<String>,
    target_kind: Option<String>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/audit/events", get(list_audit_events))
}

async fn list_audit_events(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Query(query): Query<AuditQuery>,
) -> Result<Json<AuditEventCollection>, ApiError> {
    let limit = normalized_limit(query.limit)?;
    let event_type = normalize_filter_token(query.event_type, "eventType")?;
    let actor_type = normalize_filter_token(query.actor_type, "actorType")?;
    let target_kind = normalize_filter_token(query.target_kind, "targetKind")?;

    let items = state
        .db
        .list_recent_audit_events(
            current_owner.company_id,
            event_type.as_deref(),
            actor_type.as_deref(),
            target_kind.as_deref(),
            limit,
        )
        .await
        .map_err(map_repo_error)?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(AuditEventCollection::new(items)))
}

fn normalized_limit(limit: Option<usize>) -> Result<usize, ApiError> {
    match limit.unwrap_or(DEFAULT_LIMIT) {
        0 => Err(ApiError::BadRequest(
            "limit must be greater than 0".to_string(),
        )),
        value => Ok(value.min(MAX_LIMIT)),
    }
}

fn normalize_filter_token(
    value: Option<String>,
    field: &'static str,
) -> Result<Option<String>, ApiError> {
    let Some(value) = value else {
        return Ok(None);
    };

    let token = value.trim();
    if token.is_empty() {
        return Err(ApiError::validation(
            "invalid audit filter",
            vec![ValidationErrorDetail::new(
                field,
                "must not be empty when provided",
            )],
        ));
    }

    if !is_valid_token(token) {
        return Err(ApiError::validation(
            "invalid audit filter",
            vec![ValidationErrorDetail::new(
                field,
                "must use alphanumeric characters plus `.`, `:`, `_`, or `-`",
            )],
        ));
    }

    Ok(Some(token.to_string()))
}

fn is_valid_token(value: &str) -> bool {
    value.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '.' | ':' | '_' | '-')
    })
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
