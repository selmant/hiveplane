use std::sync::Arc;

use axum::{extract::State, http::StatusCode};

use crate::state::AppState;

pub async fn healthz() -> StatusCode {
    StatusCode::OK
}

pub async fn readyz(State(state): State<Arc<AppState>>) -> StatusCode {
    match sqlx::query("SELECT 1").fetch_one(state.db.agent()).await {
        Ok(_) => StatusCode::OK,
        Err(err) => {
            tracing::warn!(%err, "readyz: DB check failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
