use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use flate2::{Compression, write::GzEncoder};
use thiserror::Error;

use crate::bootstrap::{ClusterInstallConfig, GeneratedBundleMetadata, values};

const GENERATED_VALUES_FILE_NAME: &str = "values.generated.yaml";
const INSTALL_README_FILE_NAME: &str = "README.md";

#[derive(Debug)]
pub struct BootstrapBundle {
    pub metadata: GeneratedBundleMetadata,
    pub archive_bytes: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum BootstrapBundleError {
    #[error("bootstrap chart path has no directory name: {0}")]
    InvalidChartPath(String),
    #[error("failed to access bundle source {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Values(#[from] values::BootstrapValuesError),
}

pub fn create_bundle_archive(
    install_config: &ClusterInstallConfig,
    bootstrap_credential: &str,
    heartbeat_grace_secs: i64,
) -> Result<BootstrapBundle, BootstrapBundleError> {
    let chart_directory_name = install_config
        .bootstrap_chart_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or_else(|| {
            BootstrapBundleError::InvalidChartPath(
                install_config.bootstrap_chart_path.display().to_string(),
            )
        })?;
    let bundle_directory_name = format!("hiveplane-bootstrap-{}", install_config.cluster_id);
    let chart_directory = PathBuf::from(&chart_directory_name);

    let metadata = GeneratedBundleMetadata {
        archive_name: format!("{bundle_directory_name}.tar.gz"),
        chart_directory: chart_directory.clone(),
        values_file_name: GENERATED_VALUES_FILE_NAME.to_string(),
        install_readme_name: INSTALL_README_FILE_NAME.to_string(),
    };

    let generated_values = values::render_generated_values(
        install_config,
        bootstrap_credential,
        heartbeat_grace_secs,
    )?;
    let install_readme = build_install_readme(install_config, &metadata);

    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut archive = tar::Builder::new(encoder);

    append_chart_directory(
        &mut archive,
        &install_config.bootstrap_chart_path,
        Path::new(&bundle_directory_name)
            .join(&chart_directory_name)
            .as_path(),
    )?;
    append_bytes(
        &mut archive,
        Path::new(&bundle_directory_name).join(GENERATED_VALUES_FILE_NAME),
        generated_values.as_bytes(),
    )?;
    append_bytes(
        &mut archive,
        Path::new(&bundle_directory_name).join(INSTALL_README_FILE_NAME),
        install_readme.as_bytes(),
    )?;

    let encoder = archive
        .into_inner()
        .map_err(|source| BootstrapBundleError::Io {
            path: metadata.archive_name.clone(),
            source,
        })?;
    let archive_bytes = encoder
        .finish()
        .map_err(|source| BootstrapBundleError::Io {
            path: metadata.archive_name.clone(),
            source,
        })?;

    Ok(BootstrapBundle {
        metadata,
        archive_bytes,
    })
}

fn append_chart_directory<W: Write>(
    archive: &mut tar::Builder<W>,
    source_root: &Path,
    destination_root: &Path,
) -> Result<(), BootstrapBundleError> {
    let entries = fs::read_dir(source_root).map_err(|source| BootstrapBundleError::Io {
        path: source_root.display().to_string(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| BootstrapBundleError::Io {
            path: source_root.display().to_string(),
            source,
        })?;
        let source_path = entry.path();
        let destination_path = destination_root.join(entry.file_name());
        let metadata = entry
            .metadata()
            .map_err(|source| BootstrapBundleError::Io {
                path: source_path.display().to_string(),
                source,
            })?;

        if metadata.is_dir() {
            append_chart_directory(archive, &source_path, &destination_path)?;
        } else if metadata.is_file() {
            archive
                .append_path_with_name(&source_path, &destination_path)
                .map_err(|source| BootstrapBundleError::Io {
                    path: source_path.display().to_string(),
                    source,
                })?;
        }
    }

    Ok(())
}

fn append_bytes<W: Write>(
    archive: &mut tar::Builder<W>,
    destination_path: PathBuf,
    bytes: &[u8],
) -> Result<(), BootstrapBundleError> {
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o644);
    header.set_size(bytes.len() as u64);
    header.set_cksum();

    archive
        .append_data(&mut header, destination_path, bytes)
        .map_err(|source| BootstrapBundleError::Io {
            path: "archive".to_string(),
            source,
        })
}

fn build_install_readme(
    install_config: &ClusterInstallConfig,
    metadata: &GeneratedBundleMetadata,
) -> String {
    format!(
        "# Hiveplane Bootstrap Bundle\n\n\
This archive contains the canonical Helm chart, generated install values, and the install command for cluster `{cluster_name}`.\n\n\
## Install\n\n\
1. Extract `{archive_name}`.\n\
2. Change into the extracted directory.\n\
3. Review `{readme_name}` and `{values_file_name}`.\n\
4. Run:\n\n\
```bash\n\
helm upgrade --install {release_name} ./{chart_directory} \\\n\
  --namespace {namespace} \\\n\
  --create-namespace \\\n\
  -f {values_file_name}\n\
```\n\n\
The generated values point the in-cluster runtime at `{api_base_url}` and include the company-scoped bootstrap enrollment credential. The operator exchanges that credential for a distinct steady-state cluster secret during registration.\n",
        cluster_name = install_config.cluster_name,
        archive_name = metadata.archive_name,
        release_name = install_config.helm_release_name,
        chart_directory = metadata.chart_directory.display(),
        namespace = install_config.namespace,
        values_file_name = metadata.values_file_name,
        readme_name = metadata.install_readme_name,
        api_base_url = install_config.public_api_base_url,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ClusterInstallConfig;
    use flate2::read::GzDecoder;
    use std::{collections::BTreeSet, io::Read};
    use tar::Archive;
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
    fn bundle_contains_chart_values_and_readme() {
        let bundle = create_bundle_archive(&install_config(), "raw-secret", 90)
            .expect("bundle should render");

        let mut archive = Archive::new(GzDecoder::new(bundle.archive_bytes.as_slice()));
        let mut names = BTreeSet::new();

        for entry in archive.entries().expect("entries should iterate") {
            let entry = entry.expect("entry should be readable");
            names.insert(
                entry
                    .path()
                    .expect("path should be present")
                    .to_string_lossy()
                    .to_string(),
            );
        }

        let bundle_root = "hiveplane-bootstrap-aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
        assert!(names.contains(&format!("{bundle_root}/hiveplane/Chart.yaml")));
        assert!(names.contains(&format!("{bundle_root}/hiveplane/values.yaml")));
        assert!(names.contains(&format!(
            "{bundle_root}/hiveplane/templates/deployment.yaml"
        )));
        assert!(names.contains(&format!("{bundle_root}/{GENERATED_VALUES_FILE_NAME}")));
        assert!(names.contains(&format!("{bundle_root}/{INSTALL_README_FILE_NAME}")));
    }

    #[test]
    fn readme_mentions_generated_values_file() {
        let bundle = create_bundle_archive(&install_config(), "raw-secret", 90)
            .expect("bundle should render");
        let mut archive = Archive::new(GzDecoder::new(bundle.archive_bytes.as_slice()));
        let mut readme = String::new();

        for entry in archive.entries().expect("entries should iterate") {
            let mut entry = entry.expect("entry should be readable");
            let path = entry.path().expect("path should be readable");
            if path.to_string_lossy().ends_with(INSTALL_README_FILE_NAME) {
                entry
                    .read_to_string(&mut readme)
                    .expect("readme should be readable");
                break;
            }
        }

        assert!(readme.contains("helm upgrade --install"));
        assert!(readme.contains("values.generated.yaml"));
        assert!(readme.contains("README.md"));
    }
}
