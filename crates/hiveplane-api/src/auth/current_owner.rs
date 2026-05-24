use std::sync::Arc;

use axum::{
    extract::{FromRef, FromRequestParts, State},
    http::request::Parts,
};
use tower_sessions::Session;
use uuid::Uuid;

use crate::{auth::session, db::repo::RepoError, error::ApiError, state::AppState};

/// Authenticated owner identity resolved from persisted session state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentOwner {
    pub user_id: Uuid,
    pub company_id: Uuid,
    pub email: String,
}

impl<S> FromRequestParts<S> for CurrentOwner
where
    Arc<AppState>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let State(app_state) = State::<Arc<AppState>>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::Internal)?;
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::Internal)?;

        let Some(active_session) = session::current_owner_session(&session)
            .await
            .map_err(|_| ApiError::Internal)?
        else {
            return Err(ApiError::Unauthorized);
        };

        let Some(owner_context) = app_state
            .db
            .find_owner_context(active_session.user_id, active_session.company_id)
            .await
            .map_err(map_repo_read_error)?
        else {
            session::clear_owner_session(&session)
                .await
                .map_err(|_| ApiError::Internal)?;
            return Err(ApiError::Unauthorized);
        };

        Ok(Self {
            user_id: owner_context.user.id,
            company_id: owner_context.company.id,
            email: owner_context.user.email_normalized,
        })
    }
}

fn map_repo_read_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}
