use std::sync::Arc;

use axum::{Json, Router, extract::State, routing::get};
use hiveplane_core::types::runtime_report::{
    RbacPreflightReport, RbacPreflightStatus as StoredRbacPreflightStatus,
};
use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::current_owner::CurrentOwner,
    bootstrap::ClusterConnectionHealth,
    db::{models::OwnerClusterStatus, repo::RepoError},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ClusterRbacHealth {
    Pass,
    Warn,
    Blocked,
    Unknown,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CurrentClusterResponse {
    pub cluster_id: Uuid,
    pub cluster_name: String,
    pub namespace: String,
    pub helm_release_name: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub registered_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_heartbeat_at: Option<OffsetDateTime>,
    pub kubernetes_version: Option<String>,
    pub operator_version: Option<String>,
    pub connection_health: ClusterConnectionHealth,
    pub rbac_health: ClusterRbacHealth,
    #[serde(with = "time::serde::rfc3339::option")]
    pub rbac_reported_at: Option<OffsetDateTime>,
    pub rbac_blocked_checks: usize,
    pub rbac_warn_checks: usize,
}

impl CurrentClusterResponse {
    fn from_status_at(
        status: OwnerClusterStatus,
        rbac_report: Option<&RbacPreflightReport>,
        now: OffsetDateTime,
        heartbeat_grace_secs: i64,
    ) -> Self {
        let cluster = status.cluster;
        let connection_health = cluster.health_at(now, heartbeat_grace_secs);
        let rbac_summary = ClusterRbacSummary::from_report(rbac_report);

        Self {
            cluster_id: cluster.cluster_id,
            cluster_name: cluster.cluster_name,
            namespace: cluster.namespace,
            helm_release_name: cluster.helm_release_name,
            registered_at: cluster.registered_at,
            last_heartbeat_at: cluster.last_heartbeat_at,
            kubernetes_version: cluster.kubernetes_version,
            operator_version: cluster.operator_version,
            connection_health,
            rbac_health: rbac_summary.health,
            rbac_reported_at: rbac_summary.reported_at,
            rbac_blocked_checks: rbac_summary.blocked_checks,
            rbac_warn_checks: rbac_summary.warn_checks,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ClusterRbacSummary {
    health: ClusterRbacHealth,
    reported_at: Option<OffsetDateTime>,
    blocked_checks: usize,
    warn_checks: usize,
}

impl ClusterRbacSummary {
    fn from_report(report: Option<&RbacPreflightReport>) -> Self {
        let Some(report) = report else {
            return Self {
                health: ClusterRbacHealth::Unknown,
                reported_at: None,
                blocked_checks: 0,
                warn_checks: 0,
            };
        };

        Self {
            health: match report.status {
                StoredRbacPreflightStatus::Pass => ClusterRbacHealth::Pass,
                StoredRbacPreflightStatus::Warn => ClusterRbacHealth::Warn,
                StoredRbacPreflightStatus::Blocked => ClusterRbacHealth::Blocked,
            },
            reported_at: Some(report.reported_at),
            blocked_checks: report
                .checks
                .iter()
                .filter(|check| check.status == StoredRbacPreflightStatus::Blocked)
                .count(),
            warn_checks: report
                .checks
                .iter()
                .filter(|check| check.status == StoredRbacPreflightStatus::Warn)
                .count(),
        }
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/clusters/current", get(current_cluster))
}

pub async fn current_cluster(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<CurrentClusterResponse>, ApiError> {
    let Some(status) = state
        .db
        .owner_cluster_status(current_owner.company_id)
        .await
        .map_err(map_repo_error)?
    else {
        return Err(ApiError::NotFound);
    };

    let rbac_report = state
        .db
        .owner_rbac_preflight_report(current_owner.company_id)
        .await
        .map_err(map_repo_error)?;

    Ok(Json(CurrentClusterResponse::from_status_at(
        status,
        rbac_report.as_ref(),
        OffsetDateTime::now_utc(),
        state.config.heartbeat_grace_secs,
    )))
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::ClusterConnection;
    use hiveplane_core::types::runtime_report::{
        RbacPreflightCheck, RbacPreflightStatus as StoredRbacPreflightStatus,
    };

    fn owner_cluster_status(
        registered_at: Option<OffsetDateTime>,
        last_heartbeat_at: Option<OffsetDateTime>,
    ) -> OwnerClusterStatus {
        OwnerClusterStatus {
            cluster: ClusterConnection {
                cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa")
                    .expect("cluster id should parse"),
                company_id: Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")
                    .expect("company id should parse"),
                cluster_name: "kind-dev".to_string(),
                namespace: "hiveplane-system".to_string(),
                helm_release_name: "hiveplane-dev".to_string(),
                registered_at,
                last_heartbeat_at,
                kubernetes_version: Some("v1.31.0".to_string()),
                operator_version: Some("0.16.0".to_string()),
                updated_at: OffsetDateTime::UNIX_EPOCH,
            },
        }
    }

    fn rbac_report(status: StoredRbacPreflightStatus) -> RbacPreflightReport {
        RbacPreflightReport {
            status,
            install_scope: "cluster-wide".to_string(),
            namespace: "hiveplane-system".to_string(),
            checks: vec![
                RbacPreflightCheck {
                    id: "pods-list".to_string(),
                    status: StoredRbacPreflightStatus::Pass,
                    title: "Can list pods".to_string(),
                    detail: "Operator can list pods.".to_string(),
                },
                RbacPreflightCheck {
                    id: "roles-create".to_string(),
                    status: StoredRbacPreflightStatus::Blocked,
                    title: "Can create Roles".to_string(),
                    detail: "Missing create on roles.".to_string(),
                },
                RbacPreflightCheck {
                    id: "rules-review".to_string(),
                    status: StoredRbacPreflightStatus::Warn,
                    title: "SelfSubjectRulesReview is narrow".to_string(),
                    detail: "Rules review returned fewer permissions than expected.".to_string(),
                },
            ],
            summary: "Live RBAC preflight report.".to_string(),
            next_step: "Review failed checks.".to_string(),
            reported_at: OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(42),
        }
    }

    #[test]
    fn response_derives_pending_health_before_registration() {
        let now = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(120);
        let response =
            CurrentClusterResponse::from_status_at(owner_cluster_status(None, None), None, now, 90);

        assert_eq!(response.connection_health, ClusterConnectionHealth::Pending);
        assert_eq!(response.registered_at, None);
        assert_eq!(response.last_heartbeat_at, None);
        assert_eq!(response.rbac_health, ClusterRbacHealth::Unknown);
        assert_eq!(response.rbac_reported_at, None);
        assert_eq!(response.rbac_blocked_checks, 0);
        assert_eq!(response.rbac_warn_checks, 0);
    }

    #[test]
    fn response_derives_stale_health_from_old_heartbeat() {
        let now = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(200);
        let rbac_report = rbac_report(StoredRbacPreflightStatus::Warn);
        let response = CurrentClusterResponse::from_status_at(
            owner_cluster_status(
                Some(OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(20)),
                Some(OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(40)),
            ),
            Some(&rbac_report),
            now,
            90,
        );

        assert_eq!(response.connection_health, ClusterConnectionHealth::Stale);
        assert_eq!(response.cluster_name, "kind-dev");
        assert_eq!(response.rbac_health, ClusterRbacHealth::Warn);
        assert_eq!(response.rbac_reported_at, Some(rbac_report.reported_at));
        assert_eq!(response.rbac_blocked_checks, 1);
        assert_eq!(response.rbac_warn_checks, 1);
    }

    #[test]
    fn rbac_summary_maps_report_statuses_to_health() {
        for (stored_status, expected_health) in [
            (StoredRbacPreflightStatus::Pass, ClusterRbacHealth::Pass),
            (StoredRbacPreflightStatus::Warn, ClusterRbacHealth::Warn),
            (
                StoredRbacPreflightStatus::Blocked,
                ClusterRbacHealth::Blocked,
            ),
        ] {
            let report = rbac_report(stored_status);
            let summary = ClusterRbacSummary::from_report(Some(&report));

            assert_eq!(summary.health, expected_health);
            assert_eq!(summary.reported_at, Some(report.reported_at));
            assert_eq!(summary.blocked_checks, 1);
            assert_eq!(summary.warn_checks, 1);
        }
    }
}
