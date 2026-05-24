use std::{str::FromStr, sync::Arc};

use crate::{
    auth::cluster::CurrentCluster,
    db::{
        models::{
            NewAuditEvent, PendingTaskApprovalInput, QuotaSnapshotInput, TaskExecutionSummaryInput,
        },
        repo::RepoError,
    },
    error::{ApiError, ValidationErrorDetail},
    read_models::{
        AuditEvent, RuntimePendingApproval, RuntimeQuotaSnapshot, RuntimeReport,
        TaskExecutionSummary,
    },
    routes::quotas::reconcile_company_quota,
    state::AppState,
};
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/cluster/reports/runtime", post(report_runtime))
}

async fn report_runtime(
    State(state): State<Arc<AppState>>,
    current_cluster: CurrentCluster,
    Json(report): Json<RuntimeReport>,
) -> Result<StatusCode, ApiError> {
    validate_runtime_report(
        current_cluster.cluster_id,
        &current_cluster.cluster_name,
        &report,
    )?;

    let quota_snapshots = report
        .quota_snapshots
        .into_iter()
        .map(quota_snapshot_input)
        .collect::<Result<Vec<_>, ApiError>>()?;
    let task_summaries = report
        .task_execution_summaries
        .into_iter()
        .map(task_execution_summary_input)
        .collect::<Vec<_>>();
    let audit_events = report
        .audit_events
        .into_iter()
        .map(runtime_audit_event_input)
        .collect::<Result<Vec<_>, ApiError>>()?;
    let pending_approvals: Vec<PendingTaskApprovalInput> = report
        .pending_approvals
        .into_iter()
        .map(pending_approval_input)
        .collect();

    state
        .db
        .upsert_quota_snapshots(current_cluster.company_id, quota_snapshots)
        .await
        .map_err(map_repo_error)?;
    state
        .db
        .upsert_task_execution_summaries(current_cluster.company_id, task_summaries)
        .await
        .map_err(map_repo_error)?;
    for event in audit_events {
        state
            .db
            .append_audit_event(current_cluster.company_id, event)
            .await
            .map_err(map_repo_error)?;
    }
    state
        .db
        .replace_pending_approvals(
            current_cluster.company_id,
            current_cluster.cluster_id,
            pending_approvals,
        )
        .await
        .map_err(map_repo_error)?;
    reconcile_company_quota(state.clone(), current_cluster.company_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

fn validate_runtime_report(
    authenticated_cluster_id: uuid::Uuid,
    authenticated_cluster_name: &str,
    report: &RuntimeReport,
) -> Result<(), ApiError> {
    let mut errors = Vec::new();

    if report.source.cluster_id != authenticated_cluster_id {
        errors.push(ValidationErrorDetail::new(
            "source.clusterId",
            "must match the authenticated cluster ID",
        ));
    }
    validate_required_field(
        "source.clusterName",
        &report.source.cluster_name,
        &mut errors,
    );
    if report.source.cluster_name.trim() != authenticated_cluster_name {
        errors.push(ValidationErrorDetail::new(
            "source.clusterName",
            "must match the authenticated cluster name",
        ));
    }

    for (index, snapshot) in report.quota_snapshots.iter().enumerate() {
        validate_quota_snapshot(index, snapshot, &mut errors);
    }
    for (index, summary) in report.task_execution_summaries.iter().enumerate() {
        validate_task_summary(index, summary, &mut errors);
    }
    for (index, event) in report.audit_events.iter().enumerate() {
        validate_audit_event(index, event, &mut errors);
    }
    for (index, approval) in report.pending_approvals.iter().enumerate() {
        validate_pending_approval(index, approval, &mut errors);
    }

    if errors.is_empty() {
        return Ok(());
    }

    Err(ApiError::validation(
        "invalid runtime report payload",
        errors,
    ))
}

fn validate_quota_snapshot(
    index: usize,
    snapshot: &RuntimeQuotaSnapshot,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    validate_required_field(
        &format!("quotaSnapshots[{index}].agent.namespace"),
        &snapshot.agent.namespace,
        errors,
    );
    validate_required_field(
        &format!("quotaSnapshots[{index}].agent.agentName"),
        &snapshot.agent.agent_name,
        errors,
    );
    validate_required_field(
        &format!("quotaSnapshots[{index}].sourceKind"),
        &snapshot.source_kind,
        errors,
    );
    if snapshot.current_tokens < 0 {
        errors.push(ValidationErrorDetail::new(
            format!("quotaSnapshots[{index}].currentTokens"),
            "must be greater than or equal to 0",
        ));
    }
    if snapshot.current_cost_microdollars < 0 {
        errors.push(ValidationErrorDetail::new(
            format!("quotaSnapshots[{index}].currentCostMicrodollars"),
            "must be greater than or equal to 0",
        ));
    }
    if !snapshot.current_cost_usd.is_finite() || snapshot.current_cost_usd < 0.0 {
        errors.push(ValidationErrorDetail::new(
            format!("quotaSnapshots[{index}].currentCostUsd"),
            "must be a finite number greater than or equal to 0",
        ));
    }
    validate_optional_non_empty(
        &format!("quotaSnapshots[{index}].budgetStatus"),
        snapshot.budget_status.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("quotaSnapshots[{index}].enforcementAction"),
        snapshot.enforcement_action.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("quotaSnapshots[{index}].enforcementReason"),
        snapshot.enforcement_reason.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("quotaSnapshots[{index}].sourceRef"),
        snapshot.source_ref.as_deref(),
        errors,
    );
}

fn validate_task_summary(
    index: usize,
    summary: &TaskExecutionSummary,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    validate_required_field(
        &format!("taskExecutionSummaries[{index}].task.namespace"),
        &summary.task.namespace,
        errors,
    );
    validate_required_field(
        &format!("taskExecutionSummaries[{index}].task.agentName"),
        &summary.task.agent_name,
        errors,
    );
    validate_required_field(
        &format!("taskExecutionSummaries[{index}].task.taskName"),
        &summary.task.task_name,
        errors,
    );
    validate_required_field(
        &format!("taskExecutionSummaries[{index}].task.historyRef"),
        &summary.task.history_ref,
        errors,
    );
    if summary.task.attempt <= 0 {
        errors.push(ValidationErrorDetail::new(
            format!("taskExecutionSummaries[{index}].task.attempt"),
            "must be greater than 0",
        ));
    }
    if summary.run_count <= 0 {
        errors.push(ValidationErrorDetail::new(
            format!("taskExecutionSummaries[{index}].runCount"),
            "must be greater than 0",
        ));
    }
    validate_optional_non_negative_float(
        &format!("taskExecutionSummaries[{index}].lastRunCostUsd"),
        summary.last_run_cost_usd,
        errors,
    );
    validate_optional_non_negative_float(
        &format!("taskExecutionSummaries[{index}].lastRunDurationSecs"),
        summary.last_run_duration_secs,
        errors,
    );
    validate_optional_non_empty(
        &format!("taskExecutionSummaries[{index}].recovery.mode"),
        summary.recovery.mode.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("taskExecutionSummaries[{index}].recovery.detail"),
        summary.recovery.detail.as_deref(),
        errors,
    );
    if let Some(tokens_used) = summary.budget.tokens_used
        && tokens_used < 0
    {
        errors.push(ValidationErrorDetail::new(
            format!("taskExecutionSummaries[{index}].budget.tokensUsed"),
            "must be greater than or equal to 0",
        ));
    }
    validate_optional_non_negative_float(
        &format!("taskExecutionSummaries[{index}].budget.costUsedUsd"),
        summary.budget.cost_used_usd,
        errors,
    );
    validate_optional_non_empty(
        &format!("taskExecutionSummaries[{index}].budget.budgetAction"),
        summary.budget.budget_action.as_deref(),
        errors,
    );
}

fn validate_audit_event(index: usize, event: &AuditEvent, errors: &mut Vec<ValidationErrorDetail>) {
    validate_required_field(
        &format!("auditEvents[{index}].actorType"),
        &event.actor_type,
        errors,
    );
    validate_optional_non_empty(
        &format!("auditEvents[{index}].actorId"),
        event.actor_id.as_deref(),
        errors,
    );
    let event_type_field = format!("auditEvents[{index}].eventType");
    validate_required_event_token(&event_type_field, &event.event_type, errors);
    let outcome_field = format!("auditEvents[{index}].outcome");
    validate_required_event_token(&outcome_field, &event.outcome, errors);
    validate_required_field(
        &format!("auditEvents[{index}].target.kind"),
        &event.target.kind,
        errors,
    );
    validate_optional_non_empty(
        &format!("auditEvents[{index}].target.namespace"),
        event.target.namespace.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("auditEvents[{index}].target.name"),
        event.target.name.as_deref(),
        errors,
    );
}

fn validate_pending_approval(
    index: usize,
    approval: &RuntimePendingApproval,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    validate_required_field(
        &format!("pendingApprovals[{index}].namespace"),
        &approval.namespace,
        errors,
    );
    validate_required_field(
        &format!("pendingApprovals[{index}].name"),
        &approval.name,
        errors,
    );
    validate_required_field(
        &format!("pendingApprovals[{index}].agentRef"),
        &approval.agent_ref,
        errors,
    );
    if approval.prompt_preview.trim().is_empty() {
        errors.push(ValidationErrorDetail::new(
            format!("pendingApprovals[{index}].promptPreview"),
            "must not be empty",
        ));
    }
    if approval.prompt_preview.chars().count() > 200 {
        errors.push(ValidationErrorDetail::new(
            format!("pendingApprovals[{index}].promptPreview"),
            "must not exceed 200 characters",
        ));
    }
    validate_optional_non_empty(
        &format!("pendingApprovals[{index}].timeout"),
        approval.timeout.as_deref(),
        errors,
    );
    validate_optional_non_empty(
        &format!("pendingApprovals[{index}].promptInitiator"),
        approval.prompt_initiator.as_deref(),
        errors,
    );
    for (approver_index, approver) in approval.approvers.iter().enumerate() {
        validate_required_field(
            &format!("pendingApprovals[{index}].approvers[{approver_index}]"),
            approver,
            errors,
        );
    }
}

fn validate_required_field(field: &str, value: &str, errors: &mut Vec<ValidationErrorDetail>) {
    if value.trim().is_empty() {
        errors.push(ValidationErrorDetail::new(
            field.to_string(),
            "must not be empty",
        ));
    }
}

fn validate_optional_non_empty(
    field: &str,
    value: Option<&str>,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    if let Some(value) = value
        && value.trim().is_empty()
    {
        errors.push(ValidationErrorDetail::new(
            field.to_string(),
            "must not be empty",
        ));
    }
}

fn validate_optional_non_negative_float(
    field: &str,
    value: Option<f64>,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    if let Some(value) = value
        && (!value.is_finite() || value < 0.0)
    {
        errors.push(ValidationErrorDetail::new(
            field.to_string(),
            "must be a finite number greater than or equal to 0",
        ));
    }
}

fn validate_required_event_token(
    field: &str,
    value: &str,
    errors: &mut Vec<ValidationErrorDetail>,
) {
    validate_required_field(field, value, errors);
    if !is_valid_event_token(value) {
        errors.push(ValidationErrorDetail::new(
            field.to_string(),
            "must use alphanumeric characters plus `.`, `:`, `_`, or `-`",
        ));
    }
}

fn is_valid_event_token(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | ':' | '_' | '-')
        })
}

fn quota_snapshot_input(snapshot: RuntimeQuotaSnapshot) -> Result<QuotaSnapshotInput, ApiError> {
    let budget_config_json = snapshot
        .budget
        .map(serde_json::to_value)
        .transpose()
        .map_err(|_| ApiError::Internal)?;
    let budget_status = parse_optional_enum_field(
        "invalid quota snapshot",
        "budgetStatus",
        snapshot.budget_status,
    )?;
    let enforcement_action = parse_optional_enum_field(
        "invalid quota snapshot",
        "enforcementAction",
        snapshot.enforcement_action,
    )?;
    let source_kind = parse_enum_field(
        "invalid quota snapshot",
        "sourceKind",
        snapshot.source_kind.trim(),
    )?;
    Ok(QuotaSnapshotInput {
        agent_namespace: snapshot.agent.namespace.trim().to_string(),
        agent_name: snapshot.agent.agent_name.trim().to_string(),
        budget_config_json,
        current_tokens: snapshot.current_tokens,
        current_cost_microdollars: snapshot.current_cost_microdollars,
        current_cost_usd: snapshot.current_cost_usd,
        budget_status,
        enforcement_action,
        enforcement_reason: snapshot.enforcement_reason.map(trimmed_option),
        source_kind,
        source_ref: snapshot.source_ref.map(trimmed_option),
        captured_at: snapshot.captured_at,
    })
}

fn task_execution_summary_input(summary: TaskExecutionSummary) -> TaskExecutionSummaryInput {
    TaskExecutionSummaryInput {
        task_namespace: summary.task.namespace.trim().to_string(),
        agent_name: summary.task.agent_name.trim().to_string(),
        task_name: summary.task.task_name.trim().to_string(),
        history_ref: summary.task.history_ref.trim().to_string(),
        attempt: summary.task.attempt,
        approval_decision_id: summary.approval_decision_id,
        last_run_cost_usd: summary.last_run_cost_usd,
        last_run_duration_secs: summary.last_run_duration_secs,
        run_count: summary.run_count,
        recovery_mode: summary.recovery.mode.map(trimmed_option),
        recovery_summary: summary.recovery.detail.map(trimmed_option),
        budget_tokens_used: summary.budget.tokens_used,
        budget_cost_used_usd: summary.budget.cost_used_usd,
        budget_action: summary.budget.budget_action.map(trimmed_option),
        summary_timestamp: summary.summary_timestamp,
        captured_at: summary.captured_at,
    }
}

fn runtime_audit_event_input(event: AuditEvent) -> Result<NewAuditEvent, ApiError> {
    let actor_type = parse_enum_field("invalid audit event", "actorType", event.actor_type.trim())?;
    let event_type = parse_enum_field("invalid audit event", "eventType", event.event_type.trim())?;
    let outcome = parse_enum_field("invalid audit event", "outcome", event.outcome.trim())?;
    Ok(NewAuditEvent {
        actor_type,
        actor_id: event.actor_id.map(trimmed_option),
        event_type,
        outcome,
        target_kind: event.target.kind.trim().to_string(),
        target_namespace: event.target.namespace.map(trimmed_option),
        target_name: event.target.name.map(trimmed_option),
        payload_json: event.payload,
        occurred_at: event.occurred_at,
    })
}

fn parse_enum_field<T>(
    context: &'static str,
    field: &'static str,
    value: &str,
) -> Result<T, ApiError>
where
    T: FromStr<Err = String>,
{
    value.parse::<T>().map_err(|error| {
        ApiError::validation(context, vec![ValidationErrorDetail::new(field, error)])
    })
}

fn parse_optional_enum_field<T>(
    context: &'static str,
    field: &'static str,
    value: Option<String>,
) -> Result<Option<T>, ApiError>
where
    T: FromStr<Err = String>,
{
    value
        .map(|value| parse_enum_field(context, field, value.trim()))
        .transpose()
}

fn trimmed_option(value: String) -> String {
    value.trim().to_string()
}

fn pending_approval_input(item: RuntimePendingApproval) -> PendingTaskApprovalInput {
    PendingTaskApprovalInput {
        namespace: item.namespace.trim().to_string(),
        name: item.name.trim().to_string(),
        agent_ref: item.agent_ref.trim().to_string(),
        prompt_initiator: item.prompt_initiator.map(trimmed_option),
        approvers: serde_json::to_value(&item.approvers).unwrap_or(serde_json::json!([])),
        timeout: item.timeout,
        prompt_preview: item.prompt_preview,
        requested_at: item.requested_at,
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
    use crate::read_models::{
        AgentIdentity, AuditTargetIdentity, BudgetUsageSummary, RecoverySummary,
        RuntimePendingApproval, RuntimeQuotaSnapshot, RuntimeReportSource, TaskExecutionIdentity,
    };
    use serde_json::json;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn valid_report() -> RuntimeReport {
        let now = OffsetDateTime::UNIX_EPOCH;
        RuntimeReport {
            source: RuntimeReportSource {
                cluster_id: Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap(),
                cluster_name: "cluster-a".to_string(),
            },
            reported_at: now,
            quota_snapshots: vec![RuntimeQuotaSnapshot {
                agent: AgentIdentity {
                    namespace: "default".to_string(),
                    agent_name: "agent-a".to_string(),
                },
                budget: None,
                current_tokens: 12,
                current_cost_microdollars: 500_000,
                current_cost_usd: 0.5,
                budget_status: Some("ok".to_string()),
                enforcement_action: None,
                enforcement_reason: None,
                source_kind: "runtime-status".to_string(),
                source_ref: Some("status-1".to_string()),
                captured_at: now,
            }],
            task_execution_summaries: vec![TaskExecutionSummary {
                task: TaskExecutionIdentity {
                    namespace: "default".to_string(),
                    agent_name: "agent-a".to_string(),
                    task_name: "task-a".to_string(),
                    history_ref: "default/agent-a/task-a/1-1.jsonl".to_string(),
                    attempt: 1,
                },
                approval_decision_id: Some(
                    Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap(),
                ),
                last_run_cost_usd: Some(0.2),
                last_run_duration_secs: Some(1.0),
                run_count: 1,
                recovery: RecoverySummary {
                    mode: Some("resume".to_string()),
                    detail: Some("restored".to_string()),
                },
                budget: BudgetUsageSummary {
                    tokens_used: Some(5),
                    cost_used_usd: Some(0.2),
                    budget_action: Some("pause".to_string()),
                },
                summary_timestamp: now,
                captured_at: now,
            }],
            audit_events: vec![AuditEvent {
                actor_type: "operator".to_string(),
                actor_id: Some("operator-1".to_string()),
                event_type: "runtime.budget_exceeded".to_string(),
                outcome: "exceeded".to_string(),
                target: AuditTargetIdentity {
                    kind: "Agent".to_string(),
                    namespace: Some("default".to_string()),
                    name: Some("agent-a".to_string()),
                },
                payload: json!({"status":"exceeded"}),
                occurred_at: now,
            }],
            pending_approvals: vec![],
        }
    }

    #[test]
    fn validation_rejects_mismatched_cluster_source() {
        let report = valid_report();
        let error = validate_runtime_report(Uuid::nil(), "cluster-a", &report)
            .expect_err("validation should fail");

        match error {
            ApiError::Validation {
                validation_errors, ..
            } => {
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "source.clusterId")
                );
            }
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn validation_rejects_invalid_attempt_and_event_type() {
        let mut report = valid_report();
        report.task_execution_summaries[0].task.attempt = 0;
        report.audit_events[0].event_type = "invalid event".to_string();

        let error = validate_runtime_report(
            report.source.cluster_id,
            &report.source.cluster_name,
            &report,
        )
        .expect_err("validation should fail");

        match error {
            ApiError::Validation {
                validation_errors, ..
            } => {
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "taskExecutionSummaries[0].task.attempt")
                );
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "auditEvents[0].eventType")
                );
            }
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn conversion_keeps_runtime_batch_json_shape_keys() {
        let report = valid_report();
        let serialized = serde_json::to_value(&report).expect("payload should serialize");

        assert!(serialized.get("quotaSnapshots").is_some());
        assert!(serialized.get("taskExecutionSummaries").is_some());
        assert!(serialized.get("auditEvents").is_some());
        assert_eq!(
            serialized["taskExecutionSummaries"][0]["approvalDecisionId"],
            json!("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")
        );
    }

    #[test]
    fn validation_rejects_invalid_pending_approval() {
        let mut report = valid_report();
        report.pending_approvals.push(RuntimePendingApproval {
            namespace: "default".to_string(),
            name: "".to_string(),
            agent_ref: "agent-a".to_string(),
            prompt_initiator: Some("owner@example.com".to_string()),
            approvers: vec!["".to_string()],
            timeout: Some("   ".to_string()),
            prompt_preview: "x".repeat(201),
            requested_at: OffsetDateTime::UNIX_EPOCH,
        });

        let error = validate_runtime_report(
            report.source.cluster_id,
            &report.source.cluster_name,
            &report,
        )
        .expect_err("validation should fail");

        match error {
            ApiError::Validation {
                validation_errors, ..
            } => {
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "pendingApprovals[0].name")
                );
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "pendingApprovals[0].approvers[0]")
                );
                assert!(
                    validation_errors
                        .iter()
                        .any(|detail| detail.field == "pendingApprovals[0].promptPreview")
                );
            }
            other => panic!("expected validation error, got {other:?}"),
        }
    }
}
