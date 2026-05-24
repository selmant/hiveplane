use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use prometheus_client::encoding::text::encode;
use tracing::info;
use tracing::warn;

use crate::metrics::Metrics;

pub struct ServerState {
    pub metrics: Arc<Metrics>,
    pub ready: Arc<AtomicBool>,
}

async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn readyz(State(state): State<Arc<ServerState>>) -> impl IntoResponse {
    if state.ready.load(Ordering::Acquire) {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready")
    }
}

async fn metrics_handler(
    State(state): State<Arc<ServerState>>,
) -> Result<impl IntoResponse, StatusCode> {
    let mut buf = String::new();
    encode(&mut buf, &state.metrics.registry).map_err(|e| {
        warn!(%e, "failed to encode prometheus metrics");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "application/openmetrics-text; version=1.0.0; charset=utf-8",
        )],
        buf,
    ))
}

pub async fn run_health_server(state: Arc<ServerState>) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    info!("health server listening on :8080");
    axum::serve(listener, app).await?;
    Ok(())
}

pub async fn run_metrics_server(state: Arc<ServerState>) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/metrics", get(metrics_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:9090").await?;
    info!("metrics server listening on :9090");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::util::ServiceExt;

    fn test_state(ready: bool) -> Arc<ServerState> {
        Arc::new(ServerState {
            metrics: Arc::new(Metrics::new()),
            ready: Arc::new(AtomicBool::new(ready)),
        })
    }

    fn health_app(state: Arc<ServerState>) -> Router {
        Router::new()
            .route("/healthz", get(healthz))
            .route("/readyz", get(readyz))
            .with_state(state)
    }

    fn metrics_app(state: Arc<ServerState>) -> Router {
        Router::new()
            .route("/metrics", get(metrics_handler))
            .with_state(state)
    }

    #[tokio::test]
    async fn test_healthz_returns_ok() {
        let state = test_state(false);
        let resp = health_app(state)
            .into_service()
            .oneshot(
                Request::get("/healthz")
                    .body(Body::empty())
                    .expect("healthz request should build"),
            )
            .await
            .expect("healthz handler should respond");
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_readyz_not_ready() {
        let state = test_state(false);
        let resp = health_app(state)
            .into_service()
            .oneshot(
                Request::get("/readyz")
                    .body(Body::empty())
                    .expect("readyz request should build"),
            )
            .await
            .expect("readyz handler should respond");
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_readyz_ready() {
        let state = test_state(true);
        let resp = health_app(state)
            .into_service()
            .oneshot(
                Request::get("/readyz")
                    .body(Body::empty())
                    .expect("readyz request should build"),
            )
            .await
            .expect("readyz handler should respond");
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_metrics_endpoint() {
        let state = test_state(true);
        let resp = metrics_app(state)
            .into_service()
            .oneshot(
                Request::get("/metrics")
                    .body(Body::empty())
                    .expect("metrics request should build"),
            )
            .await
            .expect("metrics handler should respond");
        assert_eq!(resp.status(), StatusCode::OK);
        let content_type = resp
            .headers()
            .get("content-type")
            .expect("metrics response should include content-type")
            .to_str()
            .expect("content-type should be valid utf-8");
        assert!(content_type.contains("openmetrics-text"));
    }
}
