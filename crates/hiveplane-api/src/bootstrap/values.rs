use std::{fs, path::Path};

use serde::Serialize;
use serde_yaml::{Mapping, Value};
use thiserror::Error;

use crate::bootstrap::ClusterInstallConfig;

const CANONICAL_VALUES_FILE_NAME: &str = "values.yaml";

#[derive(Debug, Error)]
pub enum BootstrapValuesError {
    #[error("failed to read canonical chart values from {path}: {source}")]
    ReadCanonicalValues {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("canonical chart values must be a YAML mapping")]
    InvalidCanonicalShape,
    #[error("canonical chart values missing expected key `{0}`")]
    MissingCanonicalKey(&'static str),
    #[error("failed to parse yaml: {0}")]
    Parse(#[from] serde_yaml::Error),
}

#[derive(Debug, Serialize)]
struct GeneratedValuesDocument {
    image: Value,
    #[serde(rename = "serviceAccount")]
    service_account: Value,
    #[serde(rename = "controlPlane")]
    control_plane: ControlPlaneValues,
    metering: MeteringValues,
    install: InstallValues,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ControlPlaneValues {
    enabled: bool,
    api_base_url: String,
    cluster_id: String,
    cluster_name: String,
    bootstrap_credential: String,
    heartbeat_grace_seconds: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MeteringValues {
    token: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallValues {
    namespace: String,
    release_name: String,
}

pub fn render_generated_values(
    install_config: &ClusterInstallConfig,
    bootstrap_credential: &str,
    heartbeat_grace_secs: i64,
) -> Result<String, BootstrapValuesError> {
    let canonical_values_path = install_config
        .bootstrap_chart_path
        .join(CANONICAL_VALUES_FILE_NAME);
    let canonical_values = fs::read_to_string(&canonical_values_path).map_err(|source| {
        BootstrapValuesError::ReadCanonicalValues {
            path: canonical_values_path.display().to_string(),
            source,
        }
    })?;

    let mut base: Value = serde_yaml::from_str(&canonical_values)?;
    let base_mapping = base
        .as_mapping()
        .ok_or(BootstrapValuesError::InvalidCanonicalShape)?;

    let image = required_mapping_value(base_mapping, "image")?;
    let service_account = required_mapping_value(base_mapping, "serviceAccount")?;

    let metering_token = uuid::Uuid::new_v4().to_string();

    let overlay = serde_yaml::to_value(GeneratedValuesDocument {
        image,
        service_account,
        control_plane: ControlPlaneValues {
            enabled: true,
            api_base_url: install_config.public_api_base_url.clone(),
            cluster_id: install_config.cluster_id.to_string(),
            cluster_name: install_config.cluster_name.clone(),
            bootstrap_credential: bootstrap_credential.to_string(),
            heartbeat_grace_seconds: heartbeat_grace_secs,
        },
        metering: MeteringValues {
            token: metering_token,
        },
        install: InstallValues {
            namespace: install_config.namespace.clone(),
            release_name: install_config.helm_release_name.clone(),
        },
    })?;

    merge_yaml(&mut base, overlay);
    Ok(serde_yaml::to_string(&base)?)
}

fn required_mapping_value(
    mapping: &Mapping,
    key: &'static str,
) -> Result<Value, BootstrapValuesError> {
    mapping
        .get(Value::String(key.to_string()))
        .cloned()
        .ok_or(BootstrapValuesError::MissingCanonicalKey(key))
}

fn merge_yaml(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Mapping(base_map), Value::Mapping(overlay_map)) => {
            for (key, value) in overlay_map {
                match base_map.get_mut(&key) {
                    Some(existing) => merge_yaml(existing, value),
                    None => {
                        base_map.insert(key, value);
                    }
                }
            }
        }
        (base_value, overlay_value) => *base_value = overlay_value,
    }
}

pub fn canonical_values_path(chart_root: &Path) -> std::path::PathBuf {
    chart_root.join(CANONICAL_VALUES_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ClusterInstallConfig;
    use std::path::PathBuf;
    use uuid::Uuid;

    fn install_config() -> ClusterInstallConfig {
        ClusterInstallConfig {
            cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa")
                .expect("cluster id should parse"),
            cluster_name: "demo-cluster".to_string(),
            namespace: "hiveplane".to_string(),
            helm_release_name: "hiveplane".to_string(),
            public_api_base_url: "https://api.example.test".to_string(),
            bootstrap_chart_path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../deploy/helm/hiveplane"),
        }
    }

    #[test]
    fn generated_values_include_control_plane_settings() {
        let rendered = render_generated_values(&install_config(), "raw-secret", 90)
            .expect("generated values should render");
        let parsed: Value = serde_yaml::from_str(&rendered).expect("yaml should parse");

        assert_eq!(parsed["controlPlane"]["enabled"], Value::Bool(true));
        assert_eq!(
            parsed["controlPlane"]["apiBaseUrl"],
            Value::String("https://api.example.test".to_string())
        );
        assert_eq!(
            parsed["controlPlane"]["bootstrapCredential"],
            Value::String("raw-secret".to_string())
        );
        assert_eq!(
            parsed["install"]["releaseName"],
            Value::String("hiveplane".to_string())
        );
        assert_eq!(
            parsed["serviceAccount"]["name"],
            Value::String("hiveplane-operator".to_string())
        );
        assert!(!parsed["metering"]["token"].as_str().unwrap().is_empty());
    }
}
