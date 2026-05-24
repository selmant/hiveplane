use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use hiveplane_core::types::runtime_report::{
    RbacPreflightCheck as StoredRbacPreflightCheck,
    RbacPreflightReport as StoredRbacPreflightReport,
    RbacPreflightStatus as StoredRbacPreflightStatus,
};
use serde::Serialize;

use crate::{
    auth::current_owner::CurrentOwner, db::repo::RepoError, error::ApiError, state::AppState,
};

const OPERATOR_SERVICE_ACCOUNT_NAME: &str = "hiveplane-operator";
const OPERATOR_CLUSTER_ROLE_NAME: &str = "hiveplane-operator";
const AGENT_SERVICE_ACCOUNT_PREFIX: &str = "hiveplane-agent-";

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RiskSeverity {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RbacRuleSummary {
    pub component: String,
    pub scope: String,
    pub resources: Vec<String>,
    pub verbs: Vec<String>,
    pub rationale: String,
    pub severity: RiskSeverity,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RbacRiskSummary {
    pub id: String,
    pub severity: RiskSeverity,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OperatorRbacSummary {
    pub install_scope: String,
    pub service_account_name: String,
    pub cluster_role_name: String,
    pub namespace: Option<String>,
    pub rules: Vec<RbacRuleSummary>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AgentRuntimeRbacSummary {
    pub role_kind: String,
    pub binding_kind: String,
    pub service_account_name_prefix: String,
    pub automount_service_account_token: bool,
    pub rules: Vec<RbacRuleSummary>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RbacPostureResponse {
    pub install_scope: String,
    pub cluster_registered: bool,
    pub operator: OperatorRbacSummary,
    pub agent_runtime: AgentRuntimeRbacSummary,
    pub risks: Vec<RbacRiskSummary>,
    pub next_step: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PreflightStatus {
    Pass,
    Warn,
    Blocked,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RbacPreflightCheck {
    pub id: String,
    pub status: PreflightStatus,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RbacPreflightResponse {
    pub status: PreflightStatus,
    pub install_scope: String,
    pub cluster_registered: bool,
    pub namespace: Option<String>,
    pub checks: Vec<RbacPreflightCheck>,
    pub summary: String,
    pub next_step: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub reported_at: Option<time::OffsetDateTime>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/security/rbac-posture", get(rbac_posture))
        .route("/security/rbac-preflight", post(rbac_preflight))
}

pub async fn rbac_posture(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<RbacPostureResponse>, ApiError> {
    let cluster_status = state
        .db
        .owner_cluster_status(current_owner.company_id)
        .await
        .map_err(map_repo_error)?;

    Ok(Json(build_rbac_posture(
        cluster_status
            .as_ref()
            .map(|status| status.cluster.namespace.as_str()),
    )))
}

pub async fn rbac_preflight(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<RbacPreflightResponse>, ApiError> {
    let cluster_status = state
        .db
        .owner_cluster_status(current_owner.company_id)
        .await
        .map_err(map_repo_error)?;

    if let Some(report) = state
        .db
        .owner_rbac_preflight_report(current_owner.company_id)
        .await
        .map_err(map_repo_error)?
    {
        return Ok(Json(build_rbac_preflight_from_report(
            cluster_status
                .as_ref()
                .map(|status| status.cluster.namespace.as_str()),
            &report,
        )));
    }

    Ok(Json(build_rbac_preflight(
        cluster_status
            .as_ref()
            .map(|status| status.cluster.namespace.as_str()),
    )))
}

fn build_rbac_posture(cluster_namespace: Option<&str>) -> RbacPostureResponse {
    let operator = OperatorRbacSummary {
        install_scope: "cluster-wide".to_string(),
        service_account_name: OPERATOR_SERVICE_ACCOUNT_NAME.to_string(),
        cluster_role_name: OPERATOR_CLUSTER_ROLE_NAME.to_string(),
        namespace: cluster_namespace.map(ToOwned::to_owned),
        rules: vec![
            RbacRuleSummary {
                component: "CRD reconciliation".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["hiveplane.dev/agents".to_string(), "hiveplane.dev/agenttasks".to_string()],
                verbs: vec![
                    "get".to_string(),
                    "list".to_string(),
                    "watch".to_string(),
                    "create".to_string(),
                    "patch".to_string(),
                    "delete".to_string(),
                ],
                rationale: "The operator watches Agent and AgentTask resources, applies hosted desired-state changes, and deletes resources removed from hosted desired state.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Child workload management".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["apps/deployments".to_string()],
                verbs: vec![
                    "get".to_string(),
                    "list".to_string(),
                    "watch".to_string(),
                    "create".to_string(),
                    "patch".to_string(),
                ],
                rationale: "Runtime Deployments are server-side-applied and garbage-collected as Agent-owned child resources.".to_string(),
                severity: RiskSeverity::High,
            },
            RbacRuleSummary {
                component: "Task pod assignment".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["core/pods".to_string()],
                verbs: vec![
                    "get".to_string(),
                    "list".to_string(),
                    "watch".to_string(),
                    "patch".to_string(),
                ],
                rationale: "The task controller finds available agent pods and patches assignment annotations; it does not create or delete pods directly.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Task input ConfigMaps".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["core/configmaps".to_string()],
                verbs: vec![
                    "get".to_string(),
                    "list".to_string(),
                    "watch".to_string(),
                    "create".to_string(),
                    "patch".to_string(),
                ],
                rationale: "The task controller server-side-applies task input ConfigMaps and watches owned ConfigMaps for reconciliation.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Credential reads and persistence".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["core/secrets".to_string()],
                verbs: vec!["get".to_string(), "patch".to_string()],
                rationale: "The operator reads user-referenced model/history Secrets and patches the stable hosted control-plane credential Secret.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Network sandboxing".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["networking.k8s.io/networkpolicies".to_string()],
                verbs: vec![
                    "get".to_string(),
                    "list".to_string(),
                    "watch".to_string(),
                    "create".to_string(),
                    "patch".to_string(),
                    "delete".to_string(),
                ],
                rationale: "Each agent reconcile can create or remove NetworkPolicies depending on sandbox settings.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Identity plumbing".to_string(),
                scope: "cluster".to_string(),
                resources: vec![
                    "core/serviceaccounts".to_string(),
                    "rbac.authorization.k8s.io/roles".to_string(),
                    "rbac.authorization.k8s.io/rolebindings".to_string(),
                ],
                verbs: vec!["create".to_string(), "patch".to_string()],
                rationale: "The operator server-side-applies a dedicated ServiceAccount, Role, and RoleBinding for every managed agent.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Webhook maintenance".to_string(),
                scope: "cluster".to_string(),
                resources: vec!["admissionregistration.k8s.io/validatingwebhookconfigurations".to_string()],
                verbs: vec!["get".to_string(), "patch".to_string()],
                rationale: "The chart self-patches the validating webhook caBundle for the fixed hiveplane-operator object.".to_string(),
                severity: RiskSeverity::Low,
            },
        ],
    };

    let agent_runtime = AgentRuntimeRbacSummary {
        role_kind: "Role".to_string(),
        binding_kind: "RoleBinding".to_string(),
        service_account_name_prefix: AGENT_SERVICE_ACCOUNT_PREFIX.to_string(),
        automount_service_account_token: true,
        rules: vec![
            RbacRuleSummary {
                component: "Task assignment lookup".to_string(),
                scope: "namespace".to_string(),
                resources: vec!["core/pods".to_string()],
                verbs: vec!["get".to_string(), "patch".to_string()],
                rationale: "The runtime reads its own pod annotations to discover the assigned task and patches completion annotations for the current execution protocol.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Input and recovery lookup".to_string(),
                scope: "namespace".to_string(),
                resources: vec!["core/configmaps".to_string()],
                verbs: vec!["get".to_string()],
                rationale: "The runtime reads the task input and optional recovery context from ConfigMaps in its namespace.".to_string(),
                severity: RiskSeverity::Medium,
            },
            RbacRuleSummary {
                component: "Task status reporting".to_string(),
                scope: "namespace".to_string(),
                resources: vec!["hiveplane.dev/agenttasks/status".to_string()],
                verbs: vec!["patch".to_string()],
                rationale: "The runtime patches AgentTask status so progress and metering results surface back to the control plane.".to_string(),
                severity: RiskSeverity::Low,
            },
        ],
    };

    let risks = vec![
        RbacRiskSummary {
            id: "operator-broad-child-resources".to_string(),
            severity: RiskSeverity::Medium,
            title: "Operator workload access is still cluster scoped".to_string(),
            detail: "The ClusterRole no longer grants full CRUD on pods, configmaps, secrets, and services, but workload and identity management still apply across namespaces.".to_string(),
        },
        RbacRiskSummary {
            id: "agent-namespace-configmap-read".to_string(),
            severity: RiskSeverity::Medium,
            title: "Agent runtime reads ConfigMaps at namespace scope".to_string(),
            detail: "The per-agent Role is small, but configmap reads are not yet narrowed to stable names. Shared namespaces increase the blast radius.".to_string(),
        },
        RbacRiskSummary {
            id: "preflight-minimum-model".to_string(),
            severity: RiskSeverity::Low,
            title: "Live preflight covers the first critical permission set".to_string(),
            detail: "The operator reports SelfSubjectAccessReview and SelfSubjectRulesReview results, but the broad-permission comparison is still intentionally scoped to the current critical probes.".to_string(),
        },
    ];

    RbacPostureResponse {
        install_scope: "cluster-wide".to_string(),
        cluster_registered: cluster_namespace.is_some(),
        operator,
        agent_runtime,
        risks,
        next_step: "Continue trimming the operator ClusterRole and then expand the live preflight model to match the tightened install surface.".to_string(),
    }
}

fn build_rbac_preflight(cluster_namespace: Option<&str>) -> RbacPreflightResponse {
    let cluster_registered = cluster_namespace.is_some();
    let mut checks = vec![RbacPreflightCheck {
        id: "intended-ruleset-defined".to_string(),
        status: PreflightStatus::Pass,
        title: "Intended RBAC ruleset is defined".to_string(),
        detail: "The control plane can enumerate the current operator and runtime permissions from the repo-backed install model.".to_string(),
    }];

    if cluster_registered {
        checks.push(RbacPreflightCheck {
            id: "cluster-registered".to_string(),
            status: PreflightStatus::Pass,
            title: "Cluster registration exists".to_string(),
            detail: "A cluster is registered to this company, so live permission probes can target a concrete namespace in the next phase.".to_string(),
        });
        checks.push(RbacPreflightCheck {
            id: "live-review-not-wired".to_string(),
            status: PreflightStatus::Warn,
            title: "Live Kubernetes review is not wired yet".to_string(),
            detail: "No operator-reported SelfSubjectAccessReview or SelfSubjectRulesReview result has reached the hosted API yet.".to_string(),
        });
        checks.push(RbacPreflightCheck {
            id: "operator-role-needs-trimming".to_string(),
            status: PreflightStatus::Warn,
            title: "Operator ClusterRole still needs trimming".to_string(),
            detail: "The current install asks for broad child-resource CRUD and should be reduced before the final preflight can pass cleanly.".to_string(),
        });

        return RbacPreflightResponse {
            status: PreflightStatus::Warn,
            install_scope: "cluster-wide".to_string(),
            cluster_registered,
            namespace: cluster_namespace.map(ToOwned::to_owned),
            checks,
            summary: "Preflight found a registered cluster and a defined intended ruleset, but live cluster-side access review has not been implemented yet.".to_string(),
            next_step: "Wait for the operator heartbeat to report live RBAC review results, then rerun preflight.".to_string(),
            reported_at: None,
        };
    }

    checks.push(RbacPreflightCheck {
        id: "cluster-registration-required".to_string(),
        status: PreflightStatus::Blocked,
        title: "Cluster registration is required before live preflight".to_string(),
        detail: "No cluster is currently registered to this company, so the control plane has nowhere to run live permission probes yet.".to_string(),
    });

    RbacPreflightResponse {
        status: PreflightStatus::Blocked,
        install_scope: "cluster-wide".to_string(),
        cluster_registered,
        namespace: None,
        checks,
        summary: "Preflight is blocked until a cluster is registered.".to_string(),
        next_step: "Register a cluster from the bootstrap bundle, then rerun preflight to add live permission checks.".to_string(),
        reported_at: None,
    }
}

fn build_rbac_preflight_from_report(
    cluster_namespace: Option<&str>,
    report: &StoredRbacPreflightReport,
) -> RbacPreflightResponse {
    RbacPreflightResponse {
        status: map_preflight_status(report.status),
        install_scope: report.install_scope.clone(),
        cluster_registered: cluster_namespace.is_some(),
        namespace: Some(report.namespace.clone()),
        checks: report.checks.iter().map(map_preflight_check).collect(),
        summary: report.summary.clone(),
        next_step: report.next_step.clone(),
        reported_at: Some(report.reported_at),
    }
}

fn map_preflight_status(status: StoredRbacPreflightStatus) -> PreflightStatus {
    match status {
        StoredRbacPreflightStatus::Pass => PreflightStatus::Pass,
        StoredRbacPreflightStatus::Warn => PreflightStatus::Warn,
        StoredRbacPreflightStatus::Blocked => PreflightStatus::Blocked,
    }
}

fn map_preflight_check(check: &StoredRbacPreflightCheck) -> RbacPreflightCheck {
    RbacPreflightCheck {
        id: check.id.clone(),
        status: map_preflight_status(check.status),
        title: check.title.clone(),
        detail: check.detail.clone(),
    }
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

    #[test]
    fn posture_reports_expected_defaults_before_cluster_registration() {
        let response = build_rbac_posture(None);
        assert_eq!(response.install_scope, "cluster-wide");
        assert!(!response.cluster_registered);
        assert_eq!(response.operator.service_account_name, "hiveplane-operator");
        assert_eq!(
            response.agent_runtime.service_account_name_prefix,
            "hiveplane-agent-"
        );
        assert!(response.agent_runtime.automount_service_account_token);
        assert_eq!(response.risks.len(), 3);
    }

    #[test]
    fn posture_carries_registered_namespace_when_available() {
        let response = build_rbac_posture(Some("hiveplane-system"));
        assert!(response.cluster_registered);
        assert_eq!(
            response.operator.namespace.as_deref(),
            Some("hiveplane-system")
        );
    }

    #[test]
    fn preflight_blocks_before_cluster_registration() {
        let response = build_rbac_preflight(None);
        assert_eq!(response.status, PreflightStatus::Blocked);
        assert!(!response.cluster_registered);
        assert_eq!(response.namespace, None);
        assert_eq!(response.reported_at, None);
        assert!(
            response
                .checks
                .iter()
                .any(|check| check.status == PreflightStatus::Blocked)
        );
    }

    #[test]
    fn preflight_warns_when_cluster_is_registered_but_live_reviews_are_missing() {
        let response = build_rbac_preflight(Some("hiveplane-system"));
        assert_eq!(response.status, PreflightStatus::Warn);
        assert!(response.cluster_registered);
        assert_eq!(response.namespace.as_deref(), Some("hiveplane-system"));
        assert_eq!(response.reported_at, None);
        assert!(
            response
                .checks
                .iter()
                .any(|check| check.id == "live-review-not-wired"
                    && check.status == PreflightStatus::Warn)
        );
    }

    #[test]
    fn preflight_uses_live_report_when_available() {
        let response = build_rbac_preflight_from_report(
            Some("hiveplane-system"),
            &StoredRbacPreflightReport {
                status: StoredRbacPreflightStatus::Blocked,
                install_scope: "cluster-wide".to_string(),
                namespace: "hiveplane-system".to_string(),
                checks: vec![StoredRbacPreflightCheck {
                    id: "roles-create".to_string(),
                    status: StoredRbacPreflightStatus::Blocked,
                    title: "Can create Roles".to_string(),
                    detail: "Missing create on roles.".to_string(),
                }],
                summary: "Missing install permissions.".to_string(),
                next_step: "Grant the missing permissions.".to_string(),
                reported_at: time::OffsetDateTime::UNIX_EPOCH,
            },
        );

        assert_eq!(response.status, PreflightStatus::Blocked);
        assert!(response.cluster_registered);
        assert_eq!(response.namespace.as_deref(), Some("hiveplane-system"));
        assert_eq!(response.checks[0].id, "roles-create");
        assert_eq!(response.reported_at, Some(time::OffsetDateTime::UNIX_EPOCH));
    }
}
