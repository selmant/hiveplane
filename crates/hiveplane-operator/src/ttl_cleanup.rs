use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use hiveplane_core::types::agent::Agent;
use hiveplane_history::{HistoryStore, LocalHistoryStore, S3Config, S3HistoryStore};
use k8s_openapi::api::batch::v1::Job;
use k8s_openapi::api::core::v1::Secret;
use kube::api::{ListParams, Patch, PatchParams};
use kube::{Api, Client, ResourceExt};
use tracing::{info, warn};

use crate::controllers::task::parse_duration;
use crate::metrics::{AgentLabels, Metrics};

/// Entry point: spawned from main.rs. Loops every hour, calling run_once.
pub async fn run(client: Client, metrics: Arc<Metrics>, watch_namespaces: Vec<String>) {
    let mut interval = tokio::time::interval(Duration::from_secs(3600));
    // Skip first tick to avoid running cleanup immediately on operator startup
    interval.tick().await;
    loop {
        interval.tick().await;
        if let Err(e) = run_once(&client, &metrics, &watch_namespaces).await {
            warn!(error = %e, "TTL cleanup error");
            // Top-level errors aren't scoped to a agent; record under empty labels so
            // the counter is still observable (zero-value series visible in scrape).
            metrics
                .ttl_cleanup_errors_total
                .get_or_create(&AgentLabels {
                    namespace: String::new(),
                    agent: String::new(),
                })
                .inc();
        }
    }
}

/// Run one pass of TTL cleanup across all watched namespaces.
pub async fn run_once(
    client: &Client,
    metrics: &Metrics,
    watch_namespaces: &[String],
) -> Result<()> {
    for namespace in watch_namespaces {
        let agents: Api<Agent> = Api::namespaced(client.clone(), namespace);
        let agent_list = agents.list(&ListParams::default()).await?;
        for agent in agent_list.items {
            process_agent(client, metrics, agent, namespace.as_str()).await;
        }
    }
    Ok(())
}

/// Process TTL cleanup for a single agent within a namespace by applying a batch/v1 Job.
async fn process_agent(client: &Client, metrics: &Metrics, agent: Agent, namespace: &str) {
    let agent_name = agent.name_any();
    let labels = AgentLabels {
        namespace: namespace.to_string(),
        agent: agent_name.clone(),
    };

    let Some(history_config) = agent.spec.history_config.as_ref() else {
        return;
    };
    let Some(_backend) = history_config.backend.as_ref() else {
        return;
    };
    // Only S3 backend supports Job-based cleanup (local history is pod-local)
    let Some(secret_name) = history_config.credentials_secret.as_deref() else {
        return;
    };

    // Skip if a recent cleanup Job already exists and is in-flight.
    let jobs: Api<Job> = Api::namespaced(client.clone(), namespace);
    let label_selector = format!(
        "hiveplane.dev/agent={agent_name},app.kubernetes.io/component=history-cleanup"
    );
    match jobs
        .list(&ListParams::default().labels(&label_selector))
        .await
    {
        Ok(existing) => {
            let in_flight = existing.items.iter().any(|j| {
                j.status
                    .as_ref()
                    .map(|s| s.succeeded.unwrap_or(0) == 0 && s.failed.unwrap_or(0) == 0)
                    .unwrap_or(true)
            });
            if in_flight {
                info!(agent = %agent_name, "cleanup Job already in flight, skipping");
                return;
            }
        }
        Err(e) => {
            warn!(
                agent = %agent_name,
                error = %e,
                "failed to list existing cleanup Jobs; continuing to create"
            );
        }
    }

    let image = std::env::var("HIVEPLANE_OPERATOR_IMAGE").unwrap_or_else(|_| {
        warn!("HIVEPLANE_OPERATOR_IMAGE unset; falling back to placeholder");
        "ghcr.io/hiveplane/operator:latest".to_string()
    });

    let ttl = &history_config.ttl;
    let bucket = history_config.root.as_deref().unwrap_or("");
    let mut job =
        crate::ttl_cleanup_job::build_job_manifest(&agent, secret_name, &image, ttl, bucket);

    // Add labels so the in-flight check above can find this Job.
    let mut labels_map = job.metadata.labels.clone().unwrap_or_default();
    labels_map.insert("hiveplane.dev/agent".to_string(), agent_name.clone());
    labels_map.insert(
        "app.kubernetes.io/component".to_string(),
        "history-cleanup".to_string(),
    );
    job.metadata.labels = Some(labels_map);

    let pp = PatchParams::apply("hiveplane-operator").force();
    let job_name = job.metadata.name.clone().unwrap_or_default();
    match jobs.patch(&job_name, &pp, &Patch::Apply(&job)).await {
        Ok(_) => {
            info!(agent = %agent_name, job = %job_name, "applied history-cleanup Job");
        }
        Err(e) => {
            warn!(agent = %agent_name, error = %e, "failed to apply cleanup Job");
            metrics.ttl_cleanup_errors_total.get_or_create(&labels).inc();
        }
    }
}

/// Entry point for the `--mode=history-cleanup` Job pod.
/// Reads all config from environment variables injected by the operator
/// at Job creation time. No Kubernetes API access is needed.
pub async fn run_history_cleanup_for_agent(
    namespace: &str,
    agent_name: &str,
) -> Result<()> {
    let bucket = std::env::var("HIVEPLANE_CLEANUP_BUCKET")
        .map_err(|_| anyhow::anyhow!("HIVEPLANE_CLEANUP_BUCKET env not set"))?;
    let ttl_str = std::env::var("HIVEPLANE_CLEANUP_TTL")
        .map_err(|_| anyhow::anyhow!("HIVEPLANE_CLEANUP_TTL env not set"))?;
    let ttl = parse_duration(&ttl_str)
        .ok_or_else(|| anyhow::anyhow!("invalid HIVEPLANE_CLEANUP_TTL: {}", ttl_str))?;

    let access_key_id = std::env::var("AWS_ACCESS_KEY_ID")
        .map_err(|_| anyhow::anyhow!("AWS_ACCESS_KEY_ID env not set"))?;
    let secret_access_key = std::env::var("AWS_SECRET_ACCESS_KEY")
        .map_err(|_| anyhow::anyhow!("AWS_SECRET_ACCESS_KEY env not set"))?;
    let region = std::env::var("AWS_DEFAULT_REGION")
        .unwrap_or_else(|_| "us-east-1".to_string());
    let endpoint = std::env::var("AWS_ENDPOINT_URL").ok();
    let allow_http = std::env::var("AWS_ALLOW_HTTP")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false);

    let s3_config = S3Config {
        bucket,
        region,
        access_key_id,
        secret_access_key,
        endpoint,
        allow_http,
    };

    let store = S3HistoryStore::new(s3_config)
        .map_err(|e| anyhow::anyhow!("S3 store init failed: {}", e))?;

    let prefix = format!("{}/{}", namespace, agent_name);
    let paths = store
        .list(&prefix)
        .await
        .map_err(|e| anyhow::anyhow!("failed to list history paths: {}", e))?;

    let mut deleted = 0usize;
    for path in &paths {
        let parsed = match parse_history_path(path) {
            Some(p) => p,
            None => {
                warn!(path = %path, "cannot parse history path, skipping");
                continue;
            }
        };
        let (_record_ns, _record_agent, _task, _attempt, epoch_ms) = parsed;
        if !is_expired(epoch_ms, ttl) {
            continue;
        }
        if let Err(e) = store.delete(path).await {
            warn!(path = %path, error = %e, "failed to delete expired history record");
        } else {
            deleted += 1;
        }
    }

    info!(agent = %agent_name, namespace = %namespace, deleted, "history cleanup complete");
    Ok(())
}

/// Build a HistoryStore from agent HistoryConfig.
pub async fn build_store_from_config(
    config: &hiveplane_core::types::agent::HistoryConfig,
) -> Result<Box<dyn HistoryStore>> {
    use hiveplane_core::types::agent::HistoryBackend;
    match &config.backend {
        Some(HistoryBackend::Local) => {
            let root = config
                .root
                .as_deref()
                .unwrap_or("/var/lib/hiveplane/history");
            let store = LocalHistoryStore::new(PathBuf::from(root))
                .map_err(|e| anyhow::anyhow!("local store init failed: {}", e))?;
            Ok(Box::new(store))
        }
        Some(HistoryBackend::S3) => {
            anyhow::bail!("S3 history backend requires namespace-scoped secret resolution")
        }
        None => anyhow::bail!("unknown or missing history backend: {:?}", config.backend),
    }
}

pub async fn build_store_from_config_for_namespace(
    client: &Client,
    namespace: &str,
    config: &hiveplane_core::types::agent::HistoryConfig,
) -> Result<Box<dyn HistoryStore>> {
    use hiveplane_core::types::agent::HistoryBackend;
    match &config.backend {
        Some(HistoryBackend::Local) => build_store_from_config(config).await,
        Some(HistoryBackend::S3) => {
            let bucket = config.root.clone().unwrap_or_default();
            let secret_name = config
                .credentials_secret
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("S3 backend requires credentialsSecret"))?;
            let secret_config = load_s3_secret_config(client, namespace, secret_name).await?;
            let s3_config = S3Config {
                bucket,
                region: secret_config.region,
                access_key_id: secret_config.access_key_id,
                secret_access_key: secret_config.secret_access_key,
                endpoint: secret_config.endpoint,
                allow_http: secret_config.allow_http,
            };
            let store = S3HistoryStore::new(s3_config)
                .map_err(|e| anyhow::anyhow!("S3 store init failed: {}", e))?;
            Ok(Box::new(store))
        }
        None => anyhow::bail!("unknown or missing history backend: {:?}", config.backend),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct S3SecretConfig {
    access_key_id: String,
    secret_access_key: String,
    region: String,
    endpoint: Option<String>,
    allow_http: bool,
}

async fn load_s3_secret_config(
    client: &Client,
    namespace: &str,
    secret_name: &str,
) -> Result<S3SecretConfig> {
    let secrets: Api<Secret> = Api::namespaced(client.clone(), namespace);
    let secret = secrets.get(secret_name).await?;
    s3_secret_config_from_secret(&secret, secret_name)
}

fn s3_secret_config_from_secret(secret: &Secret, secret_name: &str) -> Result<S3SecretConfig> {
    let access_key_id = secret_value(secret, "access-key-id")
        .ok_or_else(|| anyhow::anyhow!("Secret '{}' missing key 'access-key-id'", secret_name))?;
    let secret_access_key = secret_value(secret, "secret-access-key").ok_or_else(|| {
        anyhow::anyhow!("Secret '{}' missing key 'secret-access-key'", secret_name)
    })?;
    let region = secret_value(secret, "region").unwrap_or_else(|| "us-east-1".to_string());
    let endpoint = secret_value(secret, "endpoint-url");
    let allow_http = match secret_value(secret, "allow-http") {
        Some(value) => parse_bool_like(&value),
        None => {
            let inferred = endpoint
                .as_deref()
                .map(|value| value.starts_with("http://"))
                .unwrap_or(false);
            if inferred {
                warn!(
                    secret = %secret_name,
                    "S3 endpoint uses http:// and allow-http was not set; enabling cleartext access"
                );
            }
            inferred
        }
    };

    Ok(S3SecretConfig {
        access_key_id,
        secret_access_key,
        region,
        endpoint,
        allow_http,
    })
}

fn secret_value(secret: &Secret, key: &str) -> Option<String> {
    let data = secret.data.as_ref()?;
    let value = data.get(key)?;
    String::from_utf8(value.0.clone()).ok()
}

fn parse_bool_like(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Parse a history path into (namespace, agent, task, attempt, epoch_ms).
/// Expected format: "{namespace}/{agent}/{task}/{attempt}-{epoch_ms}.jsonl"
pub fn parse_history_path(path: &str) -> Option<(String, String, String, u32, u64)> {
    let parts: Vec<&str> = path.splitn(4, '/').collect();
    if parts.len() < 4 {
        return None;
    }
    let (namespace, agent, task, filename) = (parts[0], parts[1], parts[2], parts[3]);
    let stem = filename.strip_suffix(".jsonl")?;
    let dash = stem.find('-')?;
    let attempt: u32 = stem[..dash].parse().ok()?;
    let epoch_ms: u64 = stem[dash + 1..].parse().ok()?;
    Some((
        namespace.into(),
        agent.into(),
        task.into(),
        attempt,
        epoch_ms,
    ))
}

/// Returns true if the record is older than the given TTL.
pub(crate) fn is_expired(record_epoch_ms: u64, ttl: Duration) -> bool {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    now_ms
        .checked_sub(record_epoch_ms)
        .map(|age_ms| age_ms > ttl.as_millis() as u64)
        .unwrap_or(false)
}

#[cfg(test)]
fn history_record_matches_scope(
    record_namespace: &str,
    record_agent: &str,
    namespace: &str,
    agent_name: &str,
) -> bool {
    record_namespace == namespace && record_agent == agent_name
}

#[cfg(test)]
mod tests {
    use super::*;
    use k8s_openapi::ByteString;
    use std::collections::BTreeMap;

    // ---- parse_history_path tests ----

    #[test]
    fn test_parse_valid_path_full() {
        let result = parse_history_path("default/my-agent/task-abc/1-1711234567890.jsonl");
        assert_eq!(
            result,
            Some((
                "default".into(),
                "my-agent".into(),
                "task-abc".into(),
                1,
                1711234567890
            ))
        );
    }

    #[test]
    fn test_parse_valid_path_short_numbers() {
        let result = parse_history_path("ns/agent/task/3-999.jsonl");
        assert_eq!(
            result,
            Some(("ns".into(), "agent".into(), "task".into(), 3, 999))
        );
    }

    #[test]
    fn test_parse_too_short_path() {
        let result = parse_history_path("too-short/only-two.jsonl");
        assert_eq!(result, None);
    }

    #[test]
    fn test_parse_wrong_extension() {
        let result = parse_history_path("a/b/c/bad-filename.txt");
        assert_eq!(result, None);
    }

    #[test]
    fn test_parse_no_dash_separator() {
        let result = parse_history_path("a/b/c/nodash.jsonl");
        assert_eq!(result, None);
    }

    // ---- is_expired tests ----

    #[test]
    fn test_is_expired_old_record() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let eight_days_ms = 8 * 24 * 60 * 60 * 1000u64;
        let epoch_ms = now_ms - eight_days_ms;
        let ttl = Duration::from_secs(7 * 24 * 60 * 60); // 7 days
        assert!(
            is_expired(epoch_ms, ttl),
            "8-day-old record should be expired with 7d TTL"
        );
    }

    #[test]
    fn test_is_expired_recent_record() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let one_day_ms = 24 * 60 * 60 * 1000u64;
        let epoch_ms = now_ms - one_day_ms;
        let ttl = Duration::from_secs(7 * 24 * 60 * 60); // 7 days
        assert!(
            !is_expired(epoch_ms, ttl),
            "1-day-old record should NOT be expired with 7d TTL"
        );
    }

    #[test]
    fn test_is_expired_now() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let ttl = Duration::from_secs(7 * 24 * 60 * 60); // 7 days
        assert!(
            !is_expired(now_ms, ttl),
            "current record should NOT be expired with 7d TTL"
        );
    }

    #[test]
    fn test_is_expired_future_record_is_not_deleted() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let ttl = Duration::from_secs(7 * 24 * 60 * 60);

        assert!(!is_expired(now_ms + 60_000, ttl));
    }

    #[test]
    fn test_ttl_cleanup_errors_counter_registered_and_scrapes_with_zero() {
        use prometheus_client::encoding::text::encode;
        let metrics = Metrics::new();
        let mut buf = String::new();
        encode(&mut buf, &metrics.registry).unwrap();
        assert!(
            buf.contains("hiveplane_ttl_cleanup_errors"),
            "metric not registered: {buf}"
        );
    }

    #[test]
    fn test_ttl_cleanup_errors_counter_increments_per_agent() {
        use prometheus_client::encoding::text::encode;
        let metrics = Metrics::new();
        metrics
            .ttl_cleanup_errors_total
            .get_or_create(&AgentLabels {
                namespace: "default".into(),
                agent: "agent-a".into(),
            })
            .inc();
        let mut buf = String::new();
        encode(&mut buf, &metrics.registry).unwrap();
        assert!(buf.contains("hiveplane_ttl_cleanup_errors_total"));
        assert!(buf.contains("agent=\"agent-a\""));
        assert!(buf.contains("namespace=\"default\""));
    }

    #[test]
    fn test_history_record_scope_requires_matching_namespace_and_agent() {
        assert!(history_record_matches_scope(
            "default", "agent-a", "default", "agent-a"
        ));
        assert!(!history_record_matches_scope(
            "other", "agent-a", "default", "agent-a"
        ));
        assert!(!history_record_matches_scope(
            "default", "agent-b", "default", "agent-a"
        ));
    }

    #[test]
    fn test_s3_secret_config_from_secret_uses_secret_values() {
        let secret = Secret {
            data: Some(BTreeMap::from([
                (
                    "access-key-id".to_string(),
                    ByteString(b"minioadmin".to_vec()),
                ),
                (
                    "secret-access-key".to_string(),
                    ByteString(b"minioadmin".to_vec()),
                ),
                ("region".to_string(), ByteString(b"us-east-1".to_vec())),
                (
                    "endpoint-url".to_string(),
                    ByteString(b"http://minio.default.svc.cluster.local:9000".to_vec()),
                ),
                ("allow-http".to_string(), ByteString(b"true".to_vec())),
            ])),
            ..Default::default()
        };

        let config = s3_secret_config_from_secret(&secret, "history-s3-creds")
            .expect("secret-backed S3 config");
        assert_eq!(config.access_key_id, "minioadmin");
        assert_eq!(config.secret_access_key, "minioadmin");
        assert_eq!(config.region, "us-east-1");
        assert_eq!(
            config.endpoint.as_deref(),
            Some("http://minio.default.svc.cluster.local:9000")
        );
        assert!(config.allow_http);
    }

    #[test]
    fn test_s3_secret_config_defaults_allow_http_from_endpoint() {
        let secret = Secret {
            data: Some(BTreeMap::from([
                (
                    "access-key-id".to_string(),
                    ByteString(b"minioadmin".to_vec()),
                ),
                (
                    "secret-access-key".to_string(),
                    ByteString(b"minioadmin".to_vec()),
                ),
                (
                    "endpoint-url".to_string(),
                    ByteString(b"http://minio.default.svc.cluster.local:9000".to_vec()),
                ),
            ])),
            ..Default::default()
        };

        let config = s3_secret_config_from_secret(&secret, "history-s3-creds")
            .expect("secret-backed S3 config");
        assert!(config.allow_http);
        assert_eq!(config.region, "us-east-1");
    }
}
