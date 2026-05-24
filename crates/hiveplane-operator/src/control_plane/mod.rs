pub mod client;
pub mod decisions;
pub mod rbac_preflight;
pub mod reporting;
pub mod sync;

use k8s_openapi::api::core::v1::Secret;
use kube::{
    Api, Client,
    api::{Patch, PatchParams},
};
use serde_json::json;
use tokio::{
    task::JoinHandle,
    time::{self, MissedTickBehavior},
};
use tracing::{info, warn};

use crate::config::ControlPlaneConfig;

use self::client::{ControlPlaneClient, ControlPlaneClientError, RuntimeMetadata};

const CONTROL_PLANE_SECRET_NAME: &str = "hiveplane-operator-control-plane";

pub async fn register_and_spawn_control_plane(
    config: ControlPlaneConfig,
    kube_client: Client,
    metadata: RuntimeMetadata,
) -> Result<JoinHandle<()>, ControlPlaneClientError> {
    let bootstrap_client = ControlPlaneClient::new(config.clone())?;
    let registration = bootstrap_client.register(&metadata).await?;
    let mut runtime_config = config;

    if let Some(cluster_credential) = registration.cluster_credential {
        persist_cluster_secret(&kube_client, &runtime_config.namespace, &cluster_credential)
            .await?;
        runtime_config.cluster_secret = cluster_credential;
    }

    let control_plane = ControlPlaneClient::new(runtime_config.clone())?;

    info!(
        cluster_id = %runtime_config.cluster_id,
        api_base_url = %runtime_config.api_base_url,
        heartbeat_interval_secs = runtime_config.heartbeat_interval.as_secs(),
        sync_interval_secs = runtime_config.sync_interval.as_secs(),
        "registered operator with hosted control plane"
    );

    Ok(tokio::spawn(async move {
        let mut heartbeat_interval = time::interval(runtime_config.heartbeat_interval);
        heartbeat_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        heartbeat_interval.tick().await;
        let mut sync_interval = time::interval(runtime_config.sync_interval);
        sync_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // Decisions poll on a short independent interval so approvals apply
        // within seconds of the user clicking in the browser.
        let mut decisions_interval = time::interval(std::time::Duration::from_secs(5));
        decisions_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut desired_revision = 0_i64;
        let mut decisions_cursor = 0_i64;
        let mut reporting_state = reporting::ReportingState::default();

        loop {
            tokio::select! {
                _ = heartbeat_interval.tick() => {
                    let report = rbac_preflight::run(kube_client.clone(), &runtime_config.namespace).await;
                    if let Err(error) = control_plane.heartbeat(&metadata, Some(&report)).await {
                        warn!(
                            cluster_id = %runtime_config.cluster_id,
                            error = %error,
                            "failed to send hosted control-plane heartbeat"
                        );
                    }
                }
                _ = sync_interval.tick() => {
                    let previous_revision = desired_revision;
                    match sync::sync_once(kube_client.clone(), &control_plane, desired_revision).await {
                        Ok(outcome) => {
                            desired_revision = outcome.next_revision;
                            if outcome.attempted > 0 {
                                if outcome.failed == 0 {
                                    info!(
                                        cluster_id = %runtime_config.cluster_id,
                                        attempted = outcome.attempted,
                                        synced = outcome.succeeded,
                                        previous_revision,
                                        next_revision = outcome.next_revision,
                                        "completed hosted desired-state sync"
                                    );
                                } else {
                                    warn!(
                                        cluster_id = %runtime_config.cluster_id,
                                        attempted = outcome.attempted,
                                        synced = outcome.succeeded,
                                        failed = outcome.failed,
                                        retry_revision = desired_revision,
                                        "desired-state sync reported failures; retaining revision cursor for retry"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            warn!(
                                cluster_id = %runtime_config.cluster_id,
                                error = %error,
                                revision = desired_revision,
                                "failed to execute hosted desired-state sync"
                            );
                        }
                    }

                    match reporting::report_once(kube_client.clone(), &control_plane, &mut reporting_state).await {
                        Ok(outcome) => {
                            if outcome.quota_snapshots > 0 || outcome.task_execution_summaries > 0 || outcome.audit_events > 0 {
                                info!(
                                    cluster_id = %runtime_config.cluster_id,
                                    quota_snapshots = outcome.quota_snapshots,
                                    task_execution_summaries = outcome.task_execution_summaries,
                                    audit_events = outcome.audit_events,
                                    "submitted hosted runtime report batch"
                                );
                            }
                        }
                        Err(error) => {
                            warn!(
                                cluster_id = %runtime_config.cluster_id,
                                error = %error,
                                "failed to submit hosted runtime report batch"
                            );
                        }
                    }

                }
                _ = decisions_interval.tick() => {
                    match decisions::apply_once(kube_client.clone(), &control_plane, &mut decisions_cursor).await {
                        Ok(outcome) if outcome.fetched > 0 => {
                            info!(
                                cluster_id = %runtime_config.cluster_id,
                                fetched = outcome.fetched,
                                applied = outcome.applied,
                                failed = outcome.failed,
                                "applied hosted decision batch"
                            );
                        }
                        Ok(_) => {}
                        Err(error) => {
                            warn!(
                                cluster_id = %runtime_config.cluster_id,
                                error = %error,
                                "failed to fetch hosted decisions"
                            );
                        }
                    }
                }
            }
        }
    }))
}

async fn persist_cluster_secret(
    kube_client: &Client,
    namespace: &str,
    cluster_secret: &str,
) -> Result<(), ControlPlaneClientError> {
    let secrets: Api<Secret> = Api::namespaced(kube_client.clone(), namespace);
    let patch = json!({
        "stringData": {
            "cluster-secret": cluster_secret,
        }
    });

    secrets
        .patch(
            CONTROL_PLANE_SECRET_NAME,
            &PatchParams::default(),
            &Patch::Merge(&patch),
        )
        .await
        .map_err(ControlPlaneClientError::PersistClusterCredential)?;

    Ok(())
}
