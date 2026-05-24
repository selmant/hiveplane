use std::sync::Arc;

use axum::Router;

use crate::{auth::session, routes, state::AppState};

/// Build the hosted API router from shared state.
pub fn build_app(state: Arc<AppState>) -> anyhow::Result<Router> {
    let session_layer = session::session_manager_layer(state.db.agent(), state.config.as_ref())?;
    let api_router = routes::router();
    Ok(api_router.layer(session_layer).with_state(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::StatusCode;
    use http::Request;
    use tower::ServiceExt;

    use crate::Config;

    fn test_state() -> Arc<AppState> {
        Arc::new(AppState::new(Config::from_env()).expect("test AppState must be constructible"))
    }

    #[tokio::test]
    async fn healthz_returns_ok() {
        let app = build_app(test_state()).expect("app must build");
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/healthz")
                    .body(Body::empty())
                    .expect("request must be valid"),
            )
            .await
            .expect("route should respond");

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn readyz_returns_service_unavailable_without_database() {
        let app = build_app(test_state()).expect("app must build");
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/readyz")
                    .body(Body::empty())
                    .expect("request must be valid"),
            )
            .await
            .expect("route should respond");

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
