use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::{cluster::CurrentCluster, current_owner::CurrentOwner},
    db::{
        models::{NewAuditEvent, NewTaskDecision, TaskDecision},
        repo::RepoError,
        types::{AuditActorType, AuditEventType, AuditOutcome, TaskDecisionAction},
    },
    error::ApiError,
    resources::types::{ManagedResourceIdentity, ManagedResourceKind},
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // Connector endpoints
        .route("/cluster/decisions", get(list_decisions))
        .route("/cluster/decisions/{id}/applied", post(mark_applied))
        // Frontend (owner) endpoints
        .route("/agent-tasks/pending-approval", get(list_pending_approvals))
        .route(
            "/agent-tasks/{namespace}/{name}/approve",
            post(approve_task),
        )
        .route("/agent-tasks/{namespace}/{name}/reject", post(reject_task))
        .route("/agents/{namespace}/{name}/pause", post(pause_agent))
        .route("/agents/{namespace}/{name}/resume", post(resume_agent))
}

// ── Path extractors ────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct ResourcePath {
    namespace: String,
    name: String,
}

// ── Connector shapes ───────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct DecisionQuery {
    after_revision: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DecisionItem {
    id: Uuid,
    revision: i64,
    kind: String,
    namespace: String,
    name: String,
    action: String,
    actor_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DecisionListResponse {
    decisions: Vec<DecisionItem>,
    cursor: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarkAppliedRequest {
    status: String,
    #[serde(default)]
    error: Option<String>,
}

// ── Frontend shapes ────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingApprovalItem {
    cluster_id: Uuid,
    namespace: String,
    name: String,
    agent_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_initiator: Option<String>,
    approvers: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout: Option<String>,
    prompt_preview: String,
    #[serde(with = "time::serde::rfc3339")]
    requested_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    reported_at: OffsetDateTime,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingApprovalList {
    items: Vec<PendingApprovalItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DecisionRequest {
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DecisionResponse {
    decision_id: Uuid,
}

// ── Connector handlers ─────────────────────────────────────────────────────

async fn list_decisions(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Query(query): Query<DecisionQuery>,
) -> Result<Json<DecisionListResponse>, ApiError> {
    let after_revision = query.after_revision.unwrap_or(0).max(0);
    let rows = state
        .db
        .list_unapplied_decisions(current_cluster.cluster_id, after_revision, 100)
        .await
        .map_err(map_repo_error)?;

    let cursor = rows.last().map(|r| r.revision).unwrap_or(after_revision);
    let decisions = rows.into_iter().map(into_decision_item).collect();
    Ok(Json(DecisionListResponse { decisions, cursor }))
}

async fn mark_applied(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Path(id): Path<Uuid>,
    Json(body): Json<MarkAppliedRequest>,
) -> Result<StatusCode, ApiError> {
    let apply_error = match body.status.as_str() {
        "applied" => None,
        "failed" => Some(
            body.error
                .filter(|e| !e.trim().is_empty())
                .unwrap_or_else(|| "unknown error".to_string()),
        ),
        other => {
            return Err(ApiError::BadRequest(format!(
                "status must be 'applied' or 'failed', got '{other}'"
            )));
        }
    };
    state
        .db
        .mark_decision_applied(current_cluster.cluster_id, id, apply_error)
        .await
        .map_err(map_repo_error)?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Frontend handlers ──────────────────────────────────────────────────────

/// `GET /v1/agent-tasks/pending-approval`
///
/// Returns tasks currently in AwaitingApproval for the owner's company,
/// newest first. Sourced from the last runtime report tick (≤30s stale).
async fn list_pending_approvals(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<PendingApprovalList>, ApiError> {
    let rows = state
        .db
        .list_pending_approvals_for_company(current_owner.company_id)
        .await
        .map_err(map_repo_error)?;

    let items = rows
        .into_iter()
        .map(|row| PendingApprovalItem {
            cluster_id: row.cluster_id,
            namespace: row.namespace,
            name: row.name,
            agent_ref: row.agent_ref,
            prompt_initiator: row.prompt_initiator,
            approvers: row.approvers,
            timeout: row.timeout,
            prompt_preview: row.prompt_preview,
            requested_at: row.requested_at,
            reported_at: row.reported_at,
        })
        .collect();

    Ok(Json(PendingApprovalList { items }))
}

/// `POST /v1/agent-tasks/{namespace}/{name}/approve`
async fn approve_task(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<ResourcePath>,
    Json(body): Json<DecisionRequest>,
) -> Result<(StatusCode, Json<DecisionResponse>), ApiError> {
    make_decision(
        &state,
        &current_owner,
        "AgentTask",
        &path.namespace,
        &path.name,
        TaskDecisionAction::Approve,
        body.reason,
    )
    .await
}

/// `POST /v1/agent-tasks/{namespace}/{name}/reject`
async fn reject_task(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<ResourcePath>,
    Json(body): Json<DecisionRequest>,
) -> Result<(StatusCode, Json<DecisionResponse>), ApiError> {
    make_decision(
        &state,
        &current_owner,
        "AgentTask",
        &path.namespace,
        &path.name,
        TaskDecisionAction::Reject,
        body.reason,
    )
    .await
}

/// `POST /v1/agents/{namespace}/{name}/pause`
async fn pause_agent(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<ResourcePath>,
    Json(body): Json<DecisionRequest>,
) -> Result<(StatusCode, Json<DecisionResponse>), ApiError> {
    make_decision(
        &state,
        &current_owner,
        "Agent",
        &path.namespace,
        &path.name,
        TaskDecisionAction::Pause,
        body.reason,
    )
    .await
}

/// `POST /v1/agents/{namespace}/{name}/resume`
async fn resume_agent(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<ResourcePath>,
    Json(body): Json<DecisionRequest>,
) -> Result<(StatusCode, Json<DecisionResponse>), ApiError> {
    make_decision(
        &state,
        &current_owner,
        "Agent",
        &path.namespace,
        &path.name,
        TaskDecisionAction::Resume,
        body.reason,
    )
    .await
}

// ── Core decision logic ────────────────────────────────────────────────────

async fn make_decision(
    state: &Arc<AppState>,
    owner: &CurrentOwner,
    kind: &str,
    namespace: &str,
    name: &str,
    action: TaskDecisionAction,
    reason: Option<String>,
) -> Result<(StatusCode, Json<DecisionResponse>), ApiError> {
    authorize_decision_target(state, owner.company_id, kind, namespace, name).await?;

    // Resolve the cluster for this company (404 if no cluster registered yet).
    let cluster_status = state
        .db
        .owner_cluster_status(owner.company_id)
        .await
        .map_err(map_repo_error)?
        .ok_or(ApiError::NotFound)?;

    let cluster_id = cluster_status.cluster.cluster_id;
    let decision_id = Uuid::new_v4();

    state
        .db
        .record_task_decision_with_audit(
            NewTaskDecision {
                id: decision_id,
                company_id: owner.company_id,
                cluster_id,
                kind: kind.to_string(),
                namespace: namespace.to_string(),
                name: name.to_string(),
                action,
                actor_user_id: Some(owner.user_id),
                actor_email: owner.email.clone(),
                reason: reason.clone(),
            },
            owner.company_id,
            NewAuditEvent {
                actor_type: AuditActorType::Owner,
                actor_id: Some(owner.user_id.to_string()),
                event_type: AuditEventType::OwnerDecision,
                outcome: AuditOutcome::Success,
                target_kind: kind.to_string(),
                target_namespace: Some(namespace.to_string()),
                target_name: Some(name.to_string()),
                payload_json: json!({
                    "action": action.as_str(),
                    "reason": reason,
                    "decisionId": decision_id,
                }),
                occurred_at: OffsetDateTime::now_utc(),
            },
        )
        .await
        .map_err(map_repo_error)?;

    Ok((StatusCode::ACCEPTED, Json(DecisionResponse { decision_id })))
}

pub(crate) async fn authorize_decision_target(
    state: &Arc<AppState>,
    company_id: Uuid,
    kind: &str,
    namespace: &str,
    name: &str,
) -> Result<(), ApiError> {
    let resource_kind = kind
        .parse::<ManagedResourceKind>()
        .map_err(ApiError::BadRequest)?;
    let identity = ManagedResourceIdentity::new(
        resource_kind,
        namespace.trim().to_string(),
        name.trim().to_string(),
    );

    let exists = state
        .db
        .desired_resource_by_identity(company_id, &identity)
        .await
        .map_err(map_repo_error)?
        .is_some();
    if !exists {
        return Err(ApiError::NotFound);
    }

    Ok(())
}

// ── Helpers ────────────────────────────────────────────────────────────────

fn into_decision_item(row: TaskDecision) -> DecisionItem {
    DecisionItem {
        id: row.id,
        revision: row.revision,
        kind: row.kind,
        namespace: row.namespace,
        name: row.name,
        action: row.action.to_string(),
        actor_email: row.actor_email,
        reason: row.reason,
        created_at: row.created_at,
    }
}

fn map_repo_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(msg) => ApiError::Conflict(msg.to_string()),
        RepoError::Credential(_) | RepoError::Serialization(_) | RepoError::Sqlx(_) => {
            ApiError::Internal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_applied_accepts_applied_status() {
        let body: MarkAppliedRequest = serde_json::from_str(r#"{"status":"applied"}"#).unwrap();
        assert_eq!(body.status, "applied");
        assert!(body.error.is_none());
    }

    #[test]
    fn mark_applied_accepts_failed_with_error() {
        let body: MarkAppliedRequest =
            serde_json::from_str(r#"{"status":"failed","error":"patch rejected"}"#).unwrap();
        assert_eq!(body.status, "failed");
        assert_eq!(body.error.as_deref(), Some("patch rejected"));
    }

    #[test]
    fn decision_request_reason_is_optional() {
        let with_reason: DecisionRequest = serde_json::from_str(r#"{"reason":"LGTM"}"#).unwrap();
        assert_eq!(with_reason.reason.as_deref(), Some("LGTM"));

        let without: DecisionRequest = serde_json::from_str(r#"{}"#).unwrap();
        assert!(without.reason.is_none());
    }

    #[test]
    fn decision_response_serializes_decision_id() {
        let id = Uuid::nil();
        let resp = DecisionResponse { decision_id: id };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["decisionId"], serde_json::json!(id));
    }

    #[test]
    fn task_decision_action_as_str_round_trips() {
        for (action, s) in [
            (TaskDecisionAction::Approve, "approve"),
            (TaskDecisionAction::Reject, "reject"),
            (TaskDecisionAction::Pause, "pause"),
            (TaskDecisionAction::Resume, "resume"),
        ] {
            assert_eq!(action.as_str(), s);
        }
    }

    #[test]
    fn invalid_decision_kind_is_rejected() {
        let error = "NotAKind"
            .parse::<ManagedResourceKind>()
            .expect_err("kind should fail");
        assert!(error.contains("unsupported managed resource kind"));
    }
}
