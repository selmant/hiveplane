use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use hiveplane_core::types::agent::{AgentSpec, BudgetAction, BudgetConfig};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::current_owner::CurrentOwner,
    db::{
        models::{CompanyQuotaPolicyInput, NewAuditEvent, NewTaskDecision, QuotaSnapshot},
        types::{AuditActorType, AuditEventType, AuditOutcome, BudgetStatus, TaskDecisionAction},
    },
    error::{ApiError, ValidationErrorDetail},
    read_models::{
        AgentIdentity, AgentQuotaRuntimeState, AgentQuotaView, CompanyQuotaRuntimeState,
        CompanyQuotaView,
    },
    resources::{
        DesiredResource, DesiredResourceInput, ManagedResourceIdentity, ManagedResourceKind,
    },
    state::AppState,
};

use super::{
    decisions::authorize_decision_target,
    resources::{append_owner_audit_event, map_repo_error, persist_validated_resource},
};

#[derive(Debug, Deserialize)]
struct QuotaPath {
    namespace: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct UpdateQuotaRequest {
    budget: Value,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/agents/{namespace}/{name}/quota",
            get(get_agent_quota).put(update_agent_quota),
        )
        .route(
            "/companies/current/quota",
            get(get_company_quota).put(update_company_quota),
        )
        .route(
            "/companies/current/quota/runtime",
            get(get_company_quota_runtime),
        )
}

async fn get_agent_quota(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<QuotaPath>,
) -> Result<Json<AgentQuotaView>, ApiError> {
    let identity = agent_identity(path.namespace, path.name)?;
    let (resource, spec) = load_agent_resource(&state, current_owner.company_id, &identity).await?;
    let snapshot = state
        .db
        .latest_quota_snapshot_for_agent(
            current_owner.company_id,
            &identity.namespace,
            &identity.name,
        )
        .await
        .map_err(map_repo_error)?;

    Ok(Json(agent_quota_view(&resource, spec, snapshot)))
}

async fn update_agent_quota(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Path(path): Path<QuotaPath>,
    Json(payload): Json<UpdateQuotaRequest>,
) -> Result<Json<AgentQuotaView>, ApiError> {
    let identity = agent_identity(path.namespace, path.name)?;
    let (_resource, mut spec) =
        load_agent_resource(&state, current_owner.company_id, &identity).await?;
    let previous_budget = spec.budget.clone();
    spec.budget = parse_budget(payload.budget)?;

    let persisted = persist_validated_resource(
        state.clone(),
        current_owner.company_id,
        DesiredResourceInput::new(
            identity.clone(),
            serde_json::to_value(spec).map_err(|_| ApiError::Internal)?,
        ),
    )
    .await?;
    let persisted_spec = parse_agent_spec(&persisted)?;
    append_owner_audit_event(
        &state,
        &current_owner,
        AuditEventType::OwnerQuotaUpdate,
        &persisted.identity,
        persisted.desired_revision,
        json!({
            "managedResourceAction": "quota-update",
            "scope": "agent",
            "changedBudgetFields": changed_budget_fields(previous_budget, persisted_spec.budget.clone()),
            "budget": persisted_spec.budget.clone(),
        }),
    )
    .await?;
    let snapshot = state
        .db
        .latest_quota_snapshot_for_agent(
            current_owner.company_id,
            &identity.namespace,
            &identity.name,
        )
        .await
        .map_err(map_repo_error)?;

    Ok(Json(agent_quota_view(&persisted, persisted_spec, snapshot)))
}

async fn get_company_quota(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<CompanyQuotaView>, ApiError> {
    let view = reconcile_company_quota(state, current_owner.company_id).await?;
    Ok(Json(view))
}

async fn get_company_quota_runtime(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
) -> Result<Json<CompanyQuotaRuntimeState>, ApiError> {
    let view = reconcile_company_quota(state, current_owner.company_id).await?;
    Ok(Json(view.runtime))
}

async fn update_company_quota(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(payload): Json<UpdateQuotaRequest>,
) -> Result<Json<CompanyQuotaView>, ApiError> {
    let previous_budget = state
        .db
        .company_quota_policy(current_owner.company_id)
        .await
        .map_err(map_repo_error)?
        .and_then(|policy| policy.budget);
    let next_budget = parse_company_budget(payload.budget)?;
    let current = state
        .db
        .company_quota_policy(current_owner.company_id)
        .await
        .map_err(map_repo_error)?;
    let updated = state
        .db
        .upsert_company_quota_policy(
            current_owner.company_id,
            CompanyQuotaPolicyInput {
                budget: next_budget.clone(),
                current_tokens: current
                    .as_ref()
                    .map(|item| item.current_tokens)
                    .unwrap_or(0),
                current_cost_microdollars: current
                    .as_ref()
                    .map(|item| item.current_cost_microdollars)
                    .unwrap_or(0),
                current_cost_usd: current
                    .as_ref()
                    .map(|item| item.current_cost_usd)
                    .unwrap_or(0.0),
                budget_status: current.as_ref().and_then(|item| item.budget_status.clone()),
                enforcement_action: current
                    .as_ref()
                    .and_then(|item| item.enforcement_action.clone()),
                enforcement_reason: current
                    .as_ref()
                    .and_then(|item| item.enforcement_reason.clone()),
                captured_at: current.as_ref().and_then(|item| item.captured_at),
            },
        )
        .await
        .map_err(map_repo_error)?;

    state
        .db
        .append_audit_event(
            current_owner.company_id,
            NewAuditEvent {
                actor_type: AuditActorType::Owner,
                actor_id: Some(current_owner.user_id.to_string()),
                event_type: AuditEventType::OwnerQuotaUpdate,
                outcome: AuditOutcome::Success,
                target_kind: "Agent".to_string(),
                target_namespace: None,
                target_name: None,
                payload_json: json!({
                    "scope": "company",
                    "changedBudgetFields": changed_budget_fields(previous_budget, updated.budget.clone()),
                    "budget": updated.budget,
                }),
                occurred_at: OffsetDateTime::now_utc(),
            },
        )
        .await
        .map_err(map_repo_error)?;

    let view = reconcile_company_quota(state, current_owner.company_id).await?;
    Ok(Json(view))
}

pub async fn reconcile_company_quota(
    state: Arc<AppState>,
    company_id: Uuid,
) -> Result<CompanyQuotaView, ApiError> {
    let previous_policy = state
        .db
        .company_quota_policy(company_id)
        .await
        .map_err(map_repo_error)?;
    let budget = previous_policy
        .as_ref()
        .and_then(|item| item.budget.clone());
    let snapshots = state
        .db
        .list_latest_quota_snapshots_for_company(company_id)
        .await
        .map_err(map_repo_error)?;
    let aggregate = aggregate_company_quota(&budget, &snapshots);

    let updated = state
        .db
        .upsert_company_quota_policy(
            company_id,
            CompanyQuotaPolicyInput {
                budget: budget.clone(),
                current_tokens: aggregate.current_tokens,
                current_cost_microdollars: aggregate.current_cost_microdollars,
                current_cost_usd: aggregate.current_cost_usd,
                budget_status: aggregate.budget_status.clone(),
                enforcement_action: aggregate.enforcement_action.clone(),
                enforcement_reason: aggregate.enforcement_reason.clone(),
                captured_at: aggregate.captured_at,
            },
        )
        .await
        .map_err(map_repo_error)?;

    let was_exceeded = previous_policy
        .as_ref()
        .and_then(|item| item.budget_status.as_ref())
        .is_some_and(|status| status == &BudgetStatus::Exceeded);
    let is_exceeded = updated
        .budget_status
        .as_ref()
        .is_some_and(|status| status == &BudgetStatus::Exceeded);

    if !was_exceeded && is_exceeded {
        apply_company_quota_pause(state.clone(), company_id, &updated).await?;
    } else if was_exceeded && !is_exceeded {
        apply_company_quota_resume(state.clone(), company_id).await?;
    }

    let paused_agents = state
        .db
        .list_company_quota_paused_agents(company_id)
        .await
        .map_err(map_repo_error)?;

    Ok(company_quota_view(updated, paused_agents.len() as i64))
}

async fn apply_company_quota_pause(
    state: Arc<AppState>,
    company_id: Uuid,
    policy: &crate::db::models::CompanyQuotaPolicy,
) -> Result<(), ApiError> {
    let action = policy.enforcement_action.clone();
    if matches!(
        action,
        None | Some(crate::db::types::EnforcementAction::Alert)
    ) {
        return Ok(());
    }

    let cluster_status = state
        .db
        .owner_cluster_status(company_id)
        .await
        .map_err(map_repo_error)?;
    let Some(cluster_status) = cluster_status else {
        return Ok(());
    };
    let actor = state
        .db
        .first_user_for_company(company_id)
        .await
        .map_err(map_repo_error)?;
    let resources = state
        .db
        .list_desired_resources(company_id, Some(ManagedResourceKind::Agent))
        .await
        .map_err(map_repo_error)?;

    for resource in resources.into_iter().filter(|item| !item.is_deleted()) {
        let added = state
            .db
            .add_company_quota_paused_agent(
                company_id,
                &resource.identity.namespace,
                &resource.identity.name,
            )
            .await
            .map_err(map_repo_error)?;
        if !added {
            continue;
        }

        record_system_quota_decision(
            &state,
            QuotaDecision {
                cluster_id: cluster_status.cluster.cluster_id,
                company_id,
                actor: actor.as_ref(),
                namespace: &resource.identity.namespace,
                name: &resource.identity.name,
                action: TaskDecisionAction::Pause,
                reason: policy
                    .enforcement_reason
                    .clone()
                    .unwrap_or_else(|| "company shared quota exceeded".to_string()),
                audit_event_type: AuditEventType::RuntimeBudgetExceeded,
                audit_outcome: AuditOutcome::Exceeded,
            },
        )
        .await?;
    }

    Ok(())
}

async fn apply_company_quota_resume(
    state: Arc<AppState>,
    company_id: Uuid,
) -> Result<(), ApiError> {
    let cluster_status = state
        .db
        .owner_cluster_status(company_id)
        .await
        .map_err(map_repo_error)?;
    let Some(cluster_status) = cluster_status else {
        return Ok(());
    };
    let actor = state
        .db
        .first_user_for_company(company_id)
        .await
        .map_err(map_repo_error)?;
    let paused_agents = state
        .db
        .list_company_quota_paused_agents(company_id)
        .await
        .map_err(map_repo_error)?;

    for paused in paused_agents {
        let exists = authorize_decision_target(
            &state,
            company_id,
            "Agent",
            &paused.namespace,
            &paused.agent_name,
        )
        .await
        .is_ok();
        state
            .db
            .remove_company_quota_paused_agent(company_id, &paused.namespace, &paused.agent_name)
            .await
            .map_err(map_repo_error)?;
        if !exists {
            continue;
        }

        record_system_quota_decision(
            &state,
            QuotaDecision {
                cluster_id: cluster_status.cluster.cluster_id,
                company_id,
                actor: actor.as_ref(),
                namespace: &paused.namespace,
                name: &paused.agent_name,
                action: TaskDecisionAction::Resume,
                reason: "company shared quota recovered".to_string(),
                audit_event_type: AuditEventType::RuntimeBudgetRecovered,
                audit_outcome: AuditOutcome::Recovered,
            },
        )
        .await?;
    }

    Ok(())
}

struct QuotaDecision<'a> {
    cluster_id: Uuid,
    company_id: Uuid,
    actor: Option<&'a crate::db::models::User>,
    namespace: &'a str,
    name: &'a str,
    action: TaskDecisionAction,
    reason: String,
    audit_event_type: AuditEventType,
    audit_outcome: AuditOutcome,
}

async fn record_system_quota_decision(
    state: &Arc<AppState>,
    d: QuotaDecision<'_>,
) -> Result<(), ApiError> {
    let QuotaDecision {
        cluster_id,
        company_id,
        actor,
        namespace,
        name,
        action,
        reason,
        audit_event_type,
        audit_outcome,
    } = d;
    let decision_id = Uuid::new_v4();
    let actor_email = actor
        .map(|item| item.email_normalized.clone())
        .unwrap_or_else(|| "system@hiveplane.local".to_string());
    state
        .db
        .record_task_decision_with_audit(
            NewTaskDecision {
                id: decision_id,
                company_id,
                cluster_id,
                kind: "Agent".to_string(),
                namespace: namespace.to_string(),
                name: name.to_string(),
                action,
                actor_user_id: actor.map(|item| item.id),
                actor_email: actor_email.clone(),
                reason: Some(reason.clone()),
            },
            company_id,
            NewAuditEvent {
                actor_type: AuditActorType::Operator,
                actor_id: None,
                event_type: audit_event_type,
                outcome: audit_outcome,
                target_kind: "Agent".to_string(),
                target_namespace: Some(namespace.to_string()),
                target_name: Some(name.to_string()),
                payload_json: json!({
                    "decisionId": decision_id,
                    "action": action.as_str(),
                    "actorEmail": actor_email,
                    "reason": reason,
                    "scope": "company-shared-quota",
                }),
                occurred_at: OffsetDateTime::now_utc(),
            },
        )
        .await
        .map_err(map_repo_error)?;
    Ok(())
}

fn aggregate_company_quota(
    budget: &Option<BudgetConfig>,
    snapshots: &[QuotaSnapshot],
) -> AggregateCompanyQuota {
    let current_tokens = snapshots
        .iter()
        .map(|item| item.current_tokens)
        .sum::<i64>();
    let current_cost_microdollars = snapshots
        .iter()
        .map(|item| item.current_cost_microdollars)
        .sum::<i64>();
    let current_cost_usd = current_cost_microdollars as f64 / 1_000_000.0;
    let captured_at = snapshots.iter().map(|item| item.captured_at).max();

    let mut budget_status = None;
    let mut enforcement_action = None;
    let mut enforcement_reason = None;

    if let Some(budget) = budget {
        let action = budget.action.clone().unwrap_or(BudgetAction::Pause);
        if let Some(limit) = budget.max_tokens_per_hour
            && current_tokens > limit
        {
            budget_status = Some(BudgetStatus::Exceeded);
            enforcement_action = Some(match action {
                BudgetAction::Pause => crate::db::types::EnforcementAction::Pause,
                BudgetAction::Alert => crate::db::types::EnforcementAction::Alert,
                BudgetAction::Throttle => crate::db::types::EnforcementAction::Throttle,
            });
            enforcement_reason = Some(format!(
                "company shared token budget exceeded: {current_tokens} > {limit}"
            ));
        }
        if budget_status.is_none()
            && let Some(limit) = budget.max_cost_per_day
            && current_cost_usd > limit
        {
            budget_status = Some(BudgetStatus::Exceeded);
            enforcement_action = Some(match action {
                BudgetAction::Pause => crate::db::types::EnforcementAction::Pause,
                BudgetAction::Alert => crate::db::types::EnforcementAction::Alert,
                BudgetAction::Throttle => crate::db::types::EnforcementAction::Throttle,
            });
            enforcement_reason = Some(format!(
                "company shared cost budget exceeded: {:.4} > {:.4}",
                current_cost_usd, limit
            ));
        }
        if budget_status.is_none() {
            budget_status = Some(BudgetStatus::Ok);
            enforcement_reason = Some("company shared quota within budget".to_string());
        }
    }

    AggregateCompanyQuota {
        current_tokens,
        current_cost_microdollars,
        current_cost_usd,
        budget_status,
        enforcement_action,
        enforcement_reason,
        captured_at,
    }
}

#[derive(Debug)]
struct AggregateCompanyQuota {
    current_tokens: i64,
    current_cost_microdollars: i64,
    current_cost_usd: f64,
    budget_status: Option<BudgetStatus>,
    enforcement_action: Option<crate::db::types::EnforcementAction>,
    enforcement_reason: Option<String>,
    captured_at: Option<OffsetDateTime>,
}

async fn load_agent_resource(
    state: &Arc<AppState>,
    company_id: Uuid,
    identity: &ManagedResourceIdentity,
) -> Result<(DesiredResource, AgentSpec), ApiError> {
    let Some(resource) = state
        .db
        .desired_resource_by_identity(company_id, identity)
        .await
        .map_err(map_repo_error)?
    else {
        return Err(ApiError::NotFound);
    };
    let spec = parse_agent_spec(&resource)?;

    Ok((resource, spec))
}

fn parse_agent_spec(resource: &DesiredResource) -> Result<AgentSpec, ApiError> {
    serde_json::from_value(resource.spec.clone()).map_err(|_| ApiError::Internal)
}

fn parse_budget(value: Value) -> Result<Option<BudgetConfig>, ApiError> {
    if value.is_null() {
        return Ok(None);
    }

    serde_json::from_value(value).map(Some).map_err(|error| {
        ApiError::validation(
            "invalid Agent quota update",
            vec![ValidationErrorDetail::new("budget", error.to_string())],
        )
    })
}

fn parse_company_budget(value: Value) -> Result<Option<BudgetConfig>, ApiError> {
    let budget = parse_budget(value)?;
    if budget
        .as_ref()
        .and_then(|item| item.allowed_models.as_ref())
        .is_some()
    {
        return Err(ApiError::validation(
            "invalid company quota update",
            vec![ValidationErrorDetail::new(
                "budget.allowedModels",
                "allowedModels is only supported for agent-scoped quotas",
            )],
        ));
    }
    Ok(budget)
}

fn changed_budget_fields(
    before: Option<BudgetConfig>,
    after: Option<BudgetConfig>,
) -> Vec<&'static str> {
    let before = serde_json::to_value(before).unwrap_or(Value::Null);
    let after = serde_json::to_value(after).unwrap_or(Value::Null);
    let fields = [
        ("maxTokensPerHour", "maxTokensPerHour"),
        ("maxCostPerDay", "maxCostPerDay"),
        ("action", "action"),
        ("allowedModels", "allowedModels"),
    ];

    fields
        .into_iter()
        .filter_map(|(json_field, output_field)| {
            let before_value = before.get(json_field);
            let after_value = after.get(json_field);
            if before_value == after_value {
                None
            } else {
                Some(output_field)
            }
        })
        .collect()
}

fn agent_quota_view(
    resource: &DesiredResource,
    spec: AgentSpec,
    snapshot: Option<QuotaSnapshot>,
) -> AgentQuotaView {
    AgentQuotaView {
        agent: AgentIdentity {
            namespace: resource.identity.namespace.clone(),
            agent_name: resource.identity.name.clone(),
        },
        desired_revision: resource.desired_revision,
        budget: spec.budget,
        runtime: snapshot.map(|snapshot| AgentQuotaRuntimeState {
            current_tokens: snapshot.current_tokens,
            current_cost_usd: snapshot.current_cost_usd,
            budget_status: snapshot.budget_status.map(|s| s.to_string()),
            enforcement_action: snapshot.enforcement_action.map(|s| s.to_string()),
            enforcement_reason: snapshot.enforcement_reason,
            source_kind: snapshot.source_kind.to_string(),
            source_ref: snapshot.source_ref,
            captured_at: snapshot.captured_at,
        }),
    }
}

fn company_quota_view(
    policy: crate::db::models::CompanyQuotaPolicy,
    paused_agents: i64,
) -> CompanyQuotaView {
    CompanyQuotaView {
        company_id: policy.company_id,
        budget: policy.budget,
        runtime: CompanyQuotaRuntimeState {
            current_tokens: policy.current_tokens,
            current_cost_usd: policy.current_cost_usd,
            budget_status: policy.budget_status.map(|s| s.to_string()),
            enforcement_action: policy.enforcement_action.map(|s| s.to_string()),
            enforcement_reason: policy.enforcement_reason,
            captured_at: policy.captured_at,
            paused_agents,
        },
    }
}

fn agent_identity(namespace: String, name: String) -> Result<ManagedResourceIdentity, ApiError> {
    Ok(ManagedResourceIdentity::new(
        ManagedResourceKind::Agent,
        trim_non_empty(namespace, "namespace")?,
        trim_non_empty(name, "name")?,
    ))
}

fn trim_non_empty(value: String, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(format!("{field} must not be empty")));
    }

    Ok(trimmed.to_string())
}
