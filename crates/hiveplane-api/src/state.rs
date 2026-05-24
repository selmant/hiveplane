use std::sync::Arc;

use crate::{
    auth::login_throttle::LoginThrottle, billing::BillingService, config::Config,
    db::postgres::PostgresRepository,
};

/// Shared state for hosted API handlers.
#[derive(Clone, Debug)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: Arc<PostgresRepository>,
    pub billing: Arc<BillingService>,
    pub login_throttle: Arc<LoginThrottle>,
}

impl AppState {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let db = PostgresRepository::connect_lazy(&config.database_url)?;
        Ok(Self::with_db(config, db))
    }

    pub fn with_db(config: Config, db: PostgresRepository) -> Self {
        let db = Arc::new(db);
        let billing = Arc::new(BillingService::new(config.billing.clone(), Arc::clone(&db)));
        let login_throttle = Arc::new(LoginThrottle::new());
        Self {
            config: Arc::new(config),
            db,
            billing,
            login_throttle,
        }
    }
}
