pub mod bundle;
pub mod manifest;
pub mod values;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{config::Config, db::models::ClusterInstall};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterInstallConfig {
    pub cluster_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub public_api_base_url: String,
    pub bootstrap_chart_path: PathBuf,
}

impl ClusterInstallConfig {
    pub fn from_install(cluster: &ClusterInstall, config: &Config) -> Self {
        Self {
            cluster_id: cluster.cluster_id,
            cluster_name: cluster.cluster_name.clone(),
            namespace: cluster.namespace.clone(),
            helm_release_name: cluster.helm_release_name.clone(),
            public_api_base_url: config.public_api_base_url.clone(),
            bootstrap_chart_path: config.bootstrap_chart_path.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedBundleMetadata {
    pub archive_name: String,
    pub chart_directory: PathBuf,
    pub values_file_name: String,
    pub install_readme_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorRegistrationPayload {
    pub namespace: String,
    pub helm_release_name: String,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorHeartbeatPayload {
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClusterConnectionHealth {
    Pending,
    Healthy,
    Stale,
}

impl ClusterConnectionHealth {
    pub fn derive(
        registered_at: Option<OffsetDateTime>,
        last_heartbeat_at: Option<OffsetDateTime>,
        now: OffsetDateTime,
        heartbeat_grace_secs: i64,
    ) -> Self {
        let Some(last_seen_at) = registered_at.and(last_heartbeat_at.or(registered_at)) else {
            return Self::Pending;
        };

        if now - last_seen_at <= Duration::seconds(heartbeat_grace_secs) {
            Self::Healthy
        } else {
            Self::Stale
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config {
            bind_addr: "127.0.0.1:8080".parse().expect("bind addr should parse"),
            database_url: "postgres://postgres:postgres@localhost:5432/hiveplane".to_string(),
            session_cookie_name: "hiveplane_session".to_string(),
            session_cookie_secure: false,
            session_signing_secret:
                "dev-session-signing-secret-change-me-before-production-rotate-immediately"
                    .to_string(),
            session_inactivity_timeout_secs: 1_800,
            session_max_age_secs: 604_800,
            public_api_base_url: "https://api.example.test".to_string(),
            bootstrap_chart_path: PathBuf::from("/srv/charts/hiveplane"),
            heartbeat_grace_secs: 90,
            billing: None,
        }
    }

    fn test_cluster_install() -> ClusterInstall {
        ClusterInstall {
            cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa")
                .expect("cluster id should parse"),
            company_id: Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")
                .expect("company id should parse"),
            cluster_name: "demo-cluster".to_string(),
            namespace: "hiveplane".to_string(),
            helm_release_name: "hiveplane".to_string(),
            credential_hash: "$argon2id$v=19$m=19456,t=2,p=1$test$hash".to_string(),
            bootstrap_credential_hash: None,
            registered_at: None,
            last_heartbeat_at: None,
            kubernetes_version: None,
            operator_version: None,
            created_at: OffsetDateTime::UNIX_EPOCH,
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn install_config_copies_cluster_and_api_settings() {
        let install = test_cluster_install();
        let config = test_config();

        let install_config = ClusterInstallConfig::from_install(&install, &config);

        assert_eq!(install_config.cluster_id, install.cluster_id);
        assert_eq!(install_config.cluster_name, "demo-cluster");
        assert_eq!(
            install_config.public_api_base_url,
            "https://api.example.test"
        );
        assert_eq!(
            install_config.bootstrap_chart_path,
            PathBuf::from("/srv/charts/hiveplane")
        );
    }

    #[test]
    fn health_is_pending_before_registration() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::seconds(120);

        let health = ClusterConnectionHealth::derive(None, None, now, 90);

        assert_eq!(health, ClusterConnectionHealth::Pending);
    }

    #[test]
    fn health_is_healthy_with_recent_heartbeat() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::seconds(120);
        let registered_at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(30);
        let last_heartbeat_at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(70);

        let health =
            ClusterConnectionHealth::derive(Some(registered_at), Some(last_heartbeat_at), now, 90);

        assert_eq!(health, ClusterConnectionHealth::Healthy);
    }

    #[test]
    fn health_is_stale_when_grace_window_is_exceeded() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::seconds(200);
        let registered_at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(30);
        let last_heartbeat_at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(50);

        let health =
            ClusterConnectionHealth::derive(Some(registered_at), Some(last_heartbeat_at), now, 90);

        assert_eq!(health, ClusterConnectionHealth::Stale);
    }
}
