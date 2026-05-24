use std::sync::Arc;

use axum::Router;
use axum::routing::post;
use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use hyper_util::service::TowerToHyperService;
use rustls::ServerConfig;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tracing::{info, warn};

use super::handler::validate_handler;

pub fn webhook_router() -> Router {
    Router::new().route("/validate", post(validate_handler))
}

/// Serve the webhook router over TLS on port 8443.
///
/// Each connection is handled in a spawned task.
pub async fn run_webhook_tls_server(tls_config: ServerConfig) -> anyhow::Result<()> {
    let acceptor = TlsAcceptor::from(Arc::new(tls_config));
    let listener = TcpListener::bind("0.0.0.0:8443").await?;
    info!("webhook TLS server listening on :8443");

    loop {
        let (tcp, _addr) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let app = webhook_router();

        tokio::spawn(async move {
            let tls = match acceptor.accept(tcp).await {
                Ok(t) => t,
                Err(e) => {
                    warn!("TLS handshake failed: {e}");
                    return;
                }
            };

            let io = TokioIo::new(tls);
            let svc = TowerToHyperService::new(app);

            if let Err(e) = http1::Builder::new().serve_connection(io, svc).await {
                warn!("webhook connection error: {e}");
            }
        });
    }
}
