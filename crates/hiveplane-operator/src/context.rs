use std::sync::Arc;

use kube::Client;

use crate::ctrl_client::CtrlClient;
use crate::metrics::Metrics;

pub struct Context {
    pub client: Client,
    pub metrics: Arc<Metrics>,
    pub ctrl_client: Arc<CtrlClient>,
}
