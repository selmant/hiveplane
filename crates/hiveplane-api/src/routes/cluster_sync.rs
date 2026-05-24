use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    auth::cluster::CurrentCluster,
    db::{
        models::{DesiredResourceSyncUpdate, NewAuditEvent},
        repo::RepoError,
        types::{AuditActorType, AuditEventType, AuditOutcome},
    },
    error::ApiError,
    resources::{
        DesiredStateSyncResponse, ManagedResourceIdentity, SyncReportRequest, SyncReportStatus,
    },
    state::AppState,
};

const SYNC_BATCH_LIMIT: usize = 500;

#[derive(Debug, Deserialize)]
struct SyncQuery {
    after_revision: Option<i64>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/cluster/resources/sync", get(sync_resources))
        .route("/cluster/resources/sync-report", post(report_sync_result))
}

async fn sync_resources(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Query(query): Query<SyncQuery>,
) -> Result<Json<DesiredStateSyncResponse>, ApiError> {
    let after_revision = normalize_after_revision(query.after_revision)?;
    let resources = state
        .db
        .list_desired_resource_changes(
            current_cluster.company_id,
            Some(after_revision),
            SYNC_BATCH_LIMIT,
        )
        .await
        .map_err(map_repo_error)?;

    Ok(Json(DesiredStateSyncResponse::from_resources(
        after_revision,
        resources,
    )))
}

async fn report_sync_result(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Json(report): Json<SyncReportRequest>,
) -> Result<StatusCode, ApiError> {
    let desired_revision = validate_desired_revision(report.desired_revision)?;
    let sync_status = report.status;
    let sync_error = report.error.clone();
    let identity = ManagedResourceIdentity::new(
        report.kind,
        trim_non_empty(report.namespace, "namespace")?,
        trim_non_empty(report.name, "name")?,
    );
    let update_identity = identity.clone();
    let last_synced_at = OffsetDateTime::now_utc();
    let update = match report.status {
        SyncReportStatus::Applied => {
            DesiredResourceSyncUpdate::applied(update_identity, desired_revision, last_synced_at)
        }
        SyncReportStatus::Failed => DesiredResourceSyncUpdate::failed(
            update_identity,
            desired_revision,
            required_error(report.error)?,
            last_synced_at,
        ),
    };

    let Some(_) = state
        .db
        .record_desired_resource_sync(current_cluster.company_id, update)
        .await
        .map_err(map_repo_error)?
    else {
        return Err(ApiError::NotFound);
    };

    state
        .db
        .append_audit_event(
            current_cluster.company_id,
            sync_report_audit_event(
                &current_cluster,
                &identity,
                desired_revision,
                sync_status,
                sync_error,
                last_synced_at,
            ),
        )
        .await
        .map_err(map_repo_error)?;

    Ok(StatusCode::NO_CONTENT)
}

fn normalize_after_revision(after_revision: Option<i64>) -> Result<i64, ApiError> {
    let after_revision = after_revision.unwrap_or(0);
    if after_revision < 0 {
        return Err(ApiError::BadRequest(
            "after_revision must be greater than or equal to 0".to_string(),
        ));
    }

    Ok(after_revision)
}

fn validate_desired_revision(desired_revision: i64) -> Result<i64, ApiError> {
    if desired_revision <= 0 {
        return Err(ApiError::BadRequest(
            "desired_revision must be greater than 0".to_string(),
        ));
    }

    Ok(desired_revision)
}

fn trim_non_empty(value: String, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(format!("{field} must not be empty")));
    }

    Ok(trimmed.to_string())
}

fn required_error(error: Option<String>) -> Result<String, ApiError> {
    match error.map(|value| value.trim().to_string()) {
        Some(value) if !value.is_empty() => Ok(value),
        _ => Err(ApiError::BadRequest(
            "error must be provided for failed sync reports".to_string(),
        )),
    }
}

fn sync_report_audit_event(
    current_cluster: &CurrentCluster,
    identity: &ManagedResourceIdentity,
    desired_revision: i64,
    status: SyncReportStatus,
    error: Option<String>,
    occurred_at: OffsetDateTime,
) -> NewAuditEvent {
    let outcome = match status {
        SyncReportStatus::Applied => AuditOutcome::Applied,
        SyncReportStatus::Failed => AuditOutcome::Failed,
    };
    let outcome_str = outcome.to_string();
    NewAuditEvent {
        actor_type: AuditActorType::Cluster,
        actor_id: Some(current_cluster.cluster_id.to_string()),
        event_type: AuditEventType::SyncReport,
        outcome,
        target_kind: identity.kind.as_str().to_string(),
        target_namespace: Some(identity.namespace.clone()),
        target_name: Some(identity.name.clone()),
        payload_json: serde_json::json!({
            "clusterId": current_cluster.cluster_id,
            "clusterName": current_cluster.cluster_name,
            "desiredRevision": desired_revision,
            "status": outcome_str,
            "error": error,
        }),
        occurred_at,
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
