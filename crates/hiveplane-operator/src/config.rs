use std::{env, time::Duration};

use reqwest::Url;
use thiserror::Error;
use uuid::Uuid;

const DEFAULT_HEARTBEAT_INTERVAL_SECS: u64 = 30;
const DEFAULT_HELM_RELEASE_NAME: &str = "hiveplane";

pub const CONTROL_PLANE_API_BASE_URL_ENV: &str = "HIVEPLANE_CONTROL_PLANE_API_BASE_URL";
pub const CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV: &str =
    "HIVEPLANE_CONTROL_PLANE_HEARTBEAT_INTERVAL_SECONDS";
pub const CONTROL_PLANE_SYNC_INTERVAL_ENV: &str = "HIVEPLANE_CONTROL_PLANE_SYNC_INTERVAL_SECONDS";
pub const CONTROL_PLANE_CA_BUNDLE_PATH_ENV: &str = "HIVEPLANE_CONTROL_PLANE_CA_BUNDLE_PATH";
pub const CONTROL_PLANE_TLS_SKIP_VERIFY_ENV: &str = "HIVEPLANE_CONTROL_PLANE_TLS_SKIP_VERIFY";
pub const CLUSTER_ID_ENV: &str = "HIVEPLANE_CLUSTER_ID";
pub const CLUSTER_SECRET_ENV: &str = "HIVEPLANE_CLUSTER_SECRET";
pub const CLUSTER_NAME_ENV: &str = "HIVEPLANE_CLUSTER_NAME";
pub const CLUSTER_NAMESPACE_ENV: &str = "HIVEPLANE_CLUSTER_NAMESPACE";
pub const CLUSTER_HELM_RELEASE_NAME_ENV: &str = "HIVEPLANE_CLUSTER_HELM_RELEASE_NAME";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlPlaneConfig {
    pub api_base_url: Url,
    pub cluster_id: Uuid,
    pub cluster_secret: String,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    pub heartbeat_interval: Duration,
    pub sync_interval: Duration,
    pub ca_bundle_path: Option<String>,
    pub tls_skip_verify: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing required environment variable `{name}`")]
    MissingRequired { name: &'static str },
    #[error("environment variable `{name}` must not be empty")]
    EmptyValue { name: &'static str },
    #[error("environment variable `{name}` has invalid UUID `{value}`")]
    InvalidUuid { name: &'static str, value: String },
    #[error("environment variable `{name}` has invalid URL `{value}`")]
    InvalidUrl { name: &'static str, value: String },
    #[error("environment variable `{name}` must be a positive integer, got `{value}`")]
    InvalidPositiveInteger { name: &'static str, value: String },
    #[error("environment variable `{name}` must be boolean-like, got `{value}`")]
    InvalidBoolean { name: &'static str, value: String },
}

impl ControlPlaneConfig {
    pub fn from_env() -> Result<Option<Self>, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    fn from_lookup<F>(mut lookup: F) -> Result<Option<Self>, ConfigError>
    where
        F: FnMut(&str) -> Option<String>,
    {
        let api_base_url = lookup(CONTROL_PLANE_API_BASE_URL_ENV);
        let cluster_id = lookup(CLUSTER_ID_ENV);
        let cluster_secret = lookup(CLUSTER_SECRET_ENV);
        let cluster_name = lookup(CLUSTER_NAME_ENV);
        let namespace = lookup(CLUSTER_NAMESPACE_ENV);
        let helm_release_name = lookup(CLUSTER_HELM_RELEASE_NAME_ENV);
        let heartbeat_interval = lookup(CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV);
        let sync_interval = lookup(CONTROL_PLANE_SYNC_INTERVAL_ENV);
        let ca_bundle_path = lookup(CONTROL_PLANE_CA_BUNDLE_PATH_ENV);
        let tls_skip_verify = lookup(CONTROL_PLANE_TLS_SKIP_VERIFY_ENV);

        if [
            api_base_url.as_ref(),
            cluster_id.as_ref(),
            cluster_secret.as_ref(),
            cluster_name.as_ref(),
            namespace.as_ref(),
            helm_release_name.as_ref(),
            heartbeat_interval.as_ref(),
            sync_interval.as_ref(),
            ca_bundle_path.as_ref(),
            tls_skip_verify.as_ref(),
        ]
        .iter()
        .all(Option::is_none)
        {
            return Ok(None);
        }

        let api_base_url = parse_url(
            CONTROL_PLANE_API_BASE_URL_ENV,
            &required_trimmed(api_base_url, CONTROL_PLANE_API_BASE_URL_ENV)?,
        )?;
        let cluster_id = parse_uuid(
            CLUSTER_ID_ENV,
            &required_trimmed(cluster_id, CLUSTER_ID_ENV)?,
        )?;
        let cluster_secret = required_trimmed(cluster_secret, CLUSTER_SECRET_ENV)?;
        let cluster_name = required_trimmed(cluster_name, CLUSTER_NAME_ENV)?;
        let namespace = required_trimmed(namespace, CLUSTER_NAMESPACE_ENV)?;
        let helm_release_name = match helm_release_name {
            Some(value) if value.trim().is_empty() => {
                return Err(ConfigError::EmptyValue {
                    name: CLUSTER_HELM_RELEASE_NAME_ENV,
                });
            }
            Some(value) => value.trim().to_string(),
            None => DEFAULT_HELM_RELEASE_NAME.to_string(),
        };
        let heartbeat_interval = match heartbeat_interval {
            Some(value) => Duration::from_secs(parse_positive_integer(
                CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV,
                &value,
            )?),
            None => Duration::from_secs(DEFAULT_HEARTBEAT_INTERVAL_SECS),
        };
        let sync_interval = match sync_interval {
            Some(value) => Duration::from_secs(parse_positive_integer(
                CONTROL_PLANE_SYNC_INTERVAL_ENV,
                &value,
            )?),
            None => heartbeat_interval,
        };
        let ca_bundle_path = optional_trimmed(ca_bundle_path, CONTROL_PLANE_CA_BUNDLE_PATH_ENV)?;
        let tls_skip_verify = match tls_skip_verify {
            Some(value) => parse_bool_like(CONTROL_PLANE_TLS_SKIP_VERIFY_ENV, &value)?,
            None => false,
        };

        Ok(Some(Self {
            api_base_url,
            cluster_id,
            cluster_secret,
            cluster_name,
            namespace,
            helm_release_name,
            heartbeat_interval,
            sync_interval,
            ca_bundle_path,
            tls_skip_verify,
        }))
    }
}

fn required_trimmed(value: Option<String>, name: &'static str) -> Result<String, ConfigError> {
    let value = value.ok_or(ConfigError::MissingRequired { name })?;
    let value = value.trim();
    if value.is_empty() {
        return Err(ConfigError::EmptyValue { name });
    }

    Ok(value.to_string())
}

fn optional_trimmed(
    value: Option<String>,
    name: &'static str,
) -> Result<Option<String>, ConfigError> {
    match value {
        Some(value) => required_trimmed(Some(value), name).map(Some),
        None => Ok(None),
    }
}

fn parse_uuid(name: &'static str, value: &str) -> Result<Uuid, ConfigError> {
    Uuid::parse_str(value).map_err(|_| ConfigError::InvalidUuid {
        name,
        value: value.to_string(),
    })
}

fn parse_url(name: &'static str, value: &str) -> Result<Url, ConfigError> {
    let mut url = Url::parse(value).map_err(|_| ConfigError::InvalidUrl {
        name,
        value: value.to_string(),
    })?;
    if url.fragment().is_some() || url.cannot_be_a_base() {
        return Err(ConfigError::InvalidUrl {
            name,
            value: value.to_string(),
        });
    }
    if !url.path().ends_with('/') {
        let next_path = format!("{}/", url.path());
        url.set_path(&next_path);
    }

    Ok(url)
}

fn parse_positive_integer(name: &'static str, value: &str) -> Result<u64, ConfigError> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|parsed| *parsed > 0)
        .ok_or_else(|| ConfigError::InvalidPositiveInteger {
            name,
            value: value.to_string(),
        })
}

fn parse_bool_like(name: &'static str, value: &str) -> Result<bool, ConfigError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(ConfigError::InvalidBoolean {
            name,
            value: value.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn base_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            (CONTROL_PLANE_API_BASE_URL_ENV, "https://api.hiveplane.test"),
            (CLUSTER_ID_ENV, "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"),
            (CLUSTER_SECRET_ENV, "secret-123"),
            (CLUSTER_NAME_ENV, "lab-cluster"),
            (CLUSTER_NAMESPACE_ENV, "hiveplane-system"),
            (CLUSTER_HELM_RELEASE_NAME_ENV, "hiveplane"),
            (CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV, "45"),
            (CONTROL_PLANE_SYNC_INTERVAL_ENV, "15"),
        ])
    }

    #[test]
    fn control_plane_config_is_optional() {
        let config = ControlPlaneConfig::from_lookup(|_| None).expect("config lookup should pass");

        assert_eq!(config, None);
    }

    #[test]
    fn control_plane_config_parses_complete_env() {
        let env_values = base_env();
        let config = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect("config should parse")
        .expect("control plane config should be enabled");

        assert_eq!(config.api_base_url.as_str(), "https://api.hiveplane.test/");
        assert_eq!(
            config.cluster_id,
            Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap()
        );
        assert_eq!(config.cluster_secret, "secret-123");
        assert_eq!(config.cluster_name, "lab-cluster");
        assert_eq!(config.namespace, "hiveplane-system");
        assert_eq!(config.helm_release_name, "hiveplane");
        assert_eq!(config.heartbeat_interval, Duration::from_secs(45));
        assert_eq!(config.sync_interval, Duration::from_secs(15));
        assert_eq!(config.ca_bundle_path, None);
        assert!(!config.tls_skip_verify);
    }

    #[test]
    fn control_plane_config_defaults_heartbeat_interval_sync_interval_and_release_name() {
        let mut env_values = base_env();
        env_values.remove(CLUSTER_HELM_RELEASE_NAME_ENV);
        env_values.remove(CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV);
        env_values.remove(CONTROL_PLANE_SYNC_INTERVAL_ENV);

        let config = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect("config should parse")
        .expect("control plane config should be enabled");

        assert_eq!(config.helm_release_name, DEFAULT_HELM_RELEASE_NAME);
        assert_eq!(
            config.heartbeat_interval,
            Duration::from_secs(DEFAULT_HEARTBEAT_INTERVAL_SECS)
        );
        assert_eq!(
            config.sync_interval,
            Duration::from_secs(DEFAULT_HEARTBEAT_INTERVAL_SECS)
        );
        assert_eq!(config.ca_bundle_path, None);
        assert!(!config.tls_skip_verify);
    }

    #[test]
    fn control_plane_config_defaults_sync_interval_to_heartbeat_interval() {
        let mut env_values = base_env();
        env_values.remove(CONTROL_PLANE_SYNC_INTERVAL_ENV);

        let config = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect("config should parse")
        .expect("control plane config should be enabled");

        assert_eq!(config.heartbeat_interval, Duration::from_secs(45));
        assert_eq!(config.sync_interval, Duration::from_secs(45));
    }

    #[test]
    fn control_plane_config_requires_complete_fields_once_enabled() {
        let env_values =
            HashMap::from([(CONTROL_PLANE_API_BASE_URL_ENV, "https://api.hiveplane.test")]);

        let error = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect_err("partial control plane config should fail");

        assert_eq!(
            error,
            ConfigError::MissingRequired {
                name: CLUSTER_ID_ENV
            }
        );
    }

    #[test]
    fn control_plane_config_rejects_invalid_interval() {
        let mut env_values = base_env();
        env_values.insert(CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV, "0");

        let error = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect_err("invalid heartbeat interval should fail");

        assert_eq!(
            error,
            ConfigError::InvalidPositiveInteger {
                name: CONTROL_PLANE_HEARTBEAT_INTERVAL_ENV,
                value: "0".to_string(),
            }
        );
    }

    #[test]
    fn control_plane_config_rejects_invalid_sync_interval() {
        let mut env_values = base_env();
        env_values.insert(CONTROL_PLANE_SYNC_INTERVAL_ENV, "0");

        let error = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect_err("invalid sync interval should fail");

        assert_eq!(
            error,
            ConfigError::InvalidPositiveInteger {
                name: CONTROL_PLANE_SYNC_INTERVAL_ENV,
                value: "0".to_string(),
            }
        );
    }

    #[test]
    fn control_plane_config_parses_optional_tls_overrides() {
        let mut env_values = base_env();
        env_values.insert(CONTROL_PLANE_CA_BUNDLE_PATH_ENV, "/tmp/ca.pem");
        env_values.insert(CONTROL_PLANE_TLS_SKIP_VERIFY_ENV, "true");

        let config = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect("config should parse")
        .expect("control plane config should be enabled");

        assert_eq!(config.ca_bundle_path.as_deref(), Some("/tmp/ca.pem"));
        assert!(config.tls_skip_verify);
    }

    #[test]
    fn control_plane_config_rejects_invalid_tls_skip_verify_value() {
        let mut env_values = base_env();
        env_values.insert(CONTROL_PLANE_TLS_SKIP_VERIFY_ENV, "maybe");

        let error = ControlPlaneConfig::from_lookup(|key| {
            env_values.get(key).map(|value| value.to_string())
        })
        .expect_err("invalid tls skip verify value should fail");

        assert_eq!(
            error,
            ConfigError::InvalidBoolean {
                name: CONTROL_PLANE_TLS_SKIP_VERIFY_ENV,
                value: "maybe".to_string(),
            }
        );
    }

    #[test]
    fn parse_url_accepts_base_url_and_normalizes_trailing_slash() {
        let url = parse_url(CONTROL_PLANE_API_BASE_URL_ENV, "https://api.hiveplane.test")
            .expect("valid base URL should parse");

        assert_eq!(url.as_str(), "https://api.hiveplane.test/");
    }

    #[test]
    fn parse_url_rejects_fragment_url() {
        let error = parse_url(
            CONTROL_PLANE_API_BASE_URL_ENV,
            "https://api.hiveplane.test/path#fragment",
        )
        .expect_err("fragment-bearing URL should fail");

        assert_eq!(
            error,
            ConfigError::InvalidUrl {
                name: CONTROL_PLANE_API_BASE_URL_ENV,
                value: "https://api.hiveplane.test/path#fragment".to_string(),
            }
        );
    }

    #[test]
    fn parse_url_rejects_cannot_be_a_base_url() {
        let error = parse_url(CONTROL_PLANE_API_BASE_URL_ENV, "mailto:ops@hiveplane.test")
            .expect_err("cannot-be-a-base URL should fail");

        assert_eq!(
            error,
            ConfigError::InvalidUrl {
                name: CONTROL_PLANE_API_BASE_URL_ENV,
                value: "mailto:ops@hiveplane.test".to_string(),
            }
        );
    }
}
