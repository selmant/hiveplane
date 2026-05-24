use anyhow::Result;
use k8s_openapi::api::core::v1::Secret;
use kube::{Api, Client};

use hiveplane_core::Agent;
use hiveplane_core::types::agent::{HistoryBackend, HistoryConfig};
use hiveplane_history::{HistoryStore, LocalHistoryStore, S3Config, S3HistoryStore};

/// Build a HistoryStore for the given agent by reading its historyConfig from Kubernetes.
///
/// - For `local` backend (or no backend set): returns a LocalHistoryStore.
/// - For `s3` backend: reads K8s Secret for credentials and returns an S3HistoryStore.
pub async fn build_history_store(
    client: &Client,
    namespace: &str,
    agent_name: &str,
) -> Result<Box<dyn HistoryStore>> {
    let api: Api<Agent> = Api::namespaced(client.clone(), namespace);
    let agent = api.get(agent_name).await?;

    let config = agent
        .spec
        .history_config
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' has no historyConfig", agent_name))?;

    match &config.backend {
        Some(HistoryBackend::S3) => build_s3_store(client, namespace, config).await,
        Some(HistoryBackend::Local) | None => {
            let root = config
                .root
                .clone()
                .unwrap_or_else(|| "/tmp/hiveplane-history".into());
            Ok(Box::new(LocalHistoryStore::new(root.into())?))
        }
    }
}

async fn build_s3_store(
    client: &Client,
    namespace: &str,
    config: &HistoryConfig,
) -> Result<Box<dyn HistoryStore>> {
    let secret_name = config
        .credentials_secret
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("S3 backend requires credentials_secret"))?;

    let api: Api<Secret> = Api::namespaced(client.clone(), namespace);
    let secret = api.get(secret_name).await?;

    let access_key_id = secret_value(&secret, "access-key-id")
        .ok_or_else(|| anyhow::anyhow!("Secret '{}' missing key 'access-key-id'", secret_name))?;
    let secret_access_key = secret_value(&secret, "secret-access-key").ok_or_else(|| {
        anyhow::anyhow!("Secret '{}' missing key 'secret-access-key'", secret_name)
    })?;
    let region = secret_value(&secret, "region").unwrap_or_else(|| "us-east-1".to_string());
    let endpoint = secret_value(&secret, "endpoint-url");

    let allow_http = endpoint
        .as_deref()
        .is_some_and(|e| e.starts_with("http://"));

    let bucket = config.root.clone().unwrap_or_default();

    let s3_config = S3Config {
        bucket,
        region,
        access_key_id,
        secret_access_key,
        endpoint,
        allow_http,
    };

    Ok(Box::new(S3HistoryStore::new(s3_config)?))
}

/// Extract and UTF-8 decode a key from a Kubernetes Secret's data map.
fn secret_value(secret: &Secret, key: &str) -> Option<String> {
    let data = secret.data.as_ref()?;
    let byte_string = data.get(key)?;
    String::from_utf8(byte_string.0.clone()).ok()
}
