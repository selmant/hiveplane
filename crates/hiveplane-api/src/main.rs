use std::sync::Arc;

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use hiveplane_api::{Config, app::build_app, auth::session, db::postgres, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let config = Config::from_env();
    let bind_addr = config.bind_addr;
    let db = postgres::connect_and_migrate(&config.database_url).await?;
    session::migrate_session_store(db.agent()).await?;
    let state = Arc::new(AppState::with_db(config, db));
    let app = build_app(state)?;

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "hiveplane-api listening");

    axum::serve(listener, app).await?;
    Ok(())
}
