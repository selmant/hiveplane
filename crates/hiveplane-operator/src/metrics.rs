use prometheus_client::encoding::EncodeLabelSet;
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::{Histogram, exponential_buckets};
use prometheus_client::registry::Registry;

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct ReconcileLabels {
    pub controller: String,
    pub result: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct ControllerLabels {
    pub controller: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct AgentLabels {
    pub namespace: String,
    pub agent: String,
}

pub struct Metrics {
    pub registry: Registry,
    pub reconciliations_total: Family<ReconcileLabels, Counter>,
    pub reconciliation_duration_seconds: Family<ControllerLabels, Histogram>,
    pub agent_desired_replicas: Family<AgentLabels, Gauge>,
    pub agent_ready_replicas: Family<AgentLabels, Gauge>,
    pub tasks_pending: Family<AgentLabels, Gauge>,
    pub tasks_running: Family<AgentLabels, Gauge>,
    pub ttl_cleanup_errors_total: Family<AgentLabels, Counter>,
}

impl Metrics {
    pub fn new() -> Self {
        let mut registry = Registry::default();

        let reconciliations_total = Family::<ReconcileLabels, Counter>::default();
        registry.register(
            "hiveplane_reconciliations",
            "Total number of reconciliations",
            reconciliations_total.clone(),
        );

        let reconciliation_duration_seconds =
            Family::<ControllerLabels, Histogram>::new_with_constructor(|| {
                Histogram::new(exponential_buckets(0.001, 2.0, 16))
            });
        registry.register(
            "hiveplane_reconciliation_duration_seconds",
            "Duration of reconciliation in seconds",
            reconciliation_duration_seconds.clone(),
        );

        let agent_desired_replicas = Family::<AgentLabels, Gauge>::default();
        registry.register(
            "hiveplane_agent_desired_replicas",
            "Desired number of replicas per agent",
            agent_desired_replicas.clone(),
        );

        let agent_ready_replicas = Family::<AgentLabels, Gauge>::default();
        registry.register(
            "hiveplane_agent_ready_replicas",
            "Number of ready replicas per agent",
            agent_ready_replicas.clone(),
        );

        let tasks_pending = Family::<AgentLabels, Gauge>::default();
        registry.register(
            "hiveplane_tasks_pending",
            "Number of pending tasks per agent",
            tasks_pending.clone(),
        );

        let tasks_running = Family::<AgentLabels, Gauge>::default();
        registry.register(
            "hiveplane_tasks_running",
            "Number of running tasks per agent",
            tasks_running.clone(),
        );

        let ttl_cleanup_errors_total = Family::<AgentLabels, Counter>::default();
        registry.register(
            "hiveplane_ttl_cleanup_errors",
            "TTL cleanup errors per agent (failed list/store/delete operations)",
            ttl_cleanup_errors_total.clone(),
        );

        Self {
            registry,
            reconciliations_total,
            reconciliation_duration_seconds,
            agent_desired_replicas,
            agent_ready_replicas,
            tasks_pending,
            tasks_running,
            ttl_cleanup_errors_total,
        }
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prometheus_client::encoding::text::encode;

    #[test]
    fn test_metrics_new_creates_valid_registry() {
        let metrics = Metrics::new();
        let mut buf = String::new();
        encode(&mut buf, &metrics.registry).unwrap();
        assert!(buf.contains("hiveplane_reconciliations"));
        assert!(buf.contains("hiveplane_reconciliation_duration_seconds"));
        assert!(buf.contains("hiveplane_agent_desired_replicas"));
        assert!(buf.contains("hiveplane_agent_ready_replicas"));
        assert!(buf.contains("hiveplane_tasks_pending"));
        assert!(buf.contains("hiveplane_tasks_running"));
    }

    #[test]
    fn test_counter_increment_reflected_in_output() {
        let metrics = Metrics::new();
        metrics
            .reconciliations_total
            .get_or_create(&ReconcileLabels {
                controller: "agent".into(),
                result: "success".into(),
            })
            .inc();

        let mut buf = String::new();
        encode(&mut buf, &metrics.registry).unwrap();
        assert!(buf.contains("hiveplane_reconciliations_total"));
        assert!(buf.contains("controller=\"agent\""));
        assert!(buf.contains("result=\"success\""));
    }

    #[test]
    fn test_gauge_set_reflected_in_output() {
        let metrics = Metrics::new();
        metrics
            .agent_desired_replicas
            .get_or_create(&AgentLabels {
                namespace: "default".into(),
                agent: "my-agent".into(),
            })
            .set(5);

        let mut buf = String::new();
        encode(&mut buf, &metrics.registry).unwrap();
        assert!(buf.contains("namespace=\"default\""));
        assert!(buf.contains("agent=\"my-agent\""));
    }
}
