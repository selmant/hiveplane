use std::sync::Arc;

use axum::{Router, routing::get};

use crate::state::AppState;

pub mod audit;
pub mod auth;
pub mod billing;
pub mod bootstrap;
pub mod cluster_connector;
pub mod cluster_reports;
pub mod cluster_sync;
pub mod clusters;
pub mod company;
pub mod decisions;
pub mod health;
pub mod history;
pub mod llm;
pub mod manifests;
pub mod quotas;
pub mod resources;
pub mod security;

pub fn router() -> Router<Arc<AppState>> {
    let v1_router = Router::new()
        .merge(auth::router())
        .merge(audit::router())
        .merge(billing::router())
        .merge(bootstrap::router())
        .merge(cluster_connector::router())
        .merge(cluster_reports::router())
        .merge(cluster_sync::router())
        .merge(clusters::router())
        .merge(company::router())
        .merge(decisions::router())
        .merge(history::router())
        .merge(llm::router())
        .merge(manifests::router())
        .merge(quotas::router())
        .merge(resources::router())
        .merge(security::router());

    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .nest("/v1", v1_router)
}
