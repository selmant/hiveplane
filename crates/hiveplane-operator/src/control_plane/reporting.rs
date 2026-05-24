use std::collections::{BTreeMap, BTreeSet};

use hiveplane_core::types::{
    agent::{Agent, BudgetAction, BudgetStatusValue, HistoryConfig},
    task::{AgentTask, TaskPhase},
};
use kube::{Api, Client, ResourceExt, api::ListParams};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    control_plane::client::{
        ControlPlaneClient, ControlPlaneClientError, RuntimeAgentIdentity, RuntimeAuditEvent,
        RuntimeAuditTargetIdentity, RuntimeBudgetUsageSummary, RuntimePendingApproval,
        RuntimeQuotaSnapshot, RuntimeRecoverySummary, RuntimeReportRequest,
        RuntimeTaskExecutionIdentity, RuntimeTaskExecutionSummary,
    },
    history_summary::load_terminal_history_summary_for_namespace,
};

const MAX_TRACKED_AGENT_BUDGET_STATUSES: usize = 4096;
const MAX_TRACKED_TASK_ENFORCEMENT_AUDITS: usize = 16_384;

#[derive(Debug, Clone, Default)]
pub struct ReportingState {
    agent_budget_status: BTreeMap<String, Option<BudgetStatusValue>>,
    task_enforcement_audit_seen: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportingOutcome {
    pub quota_snapshots: usize,
    pub task_execution_summaries: usize,
    pub audit_events: usize,
    pub pending_approvals: usize,
}

#[derive(Debug, Error)]
pub enum ReportingError {
    #[error("failed to list Agent resources for runtime reporting: {0}")]
    ListAgents(#[source] kube::Error),
    #[error("failed to list AgentTask resources for runtime reporting: {0}")]
    ListTasks(#[source] kube::Error),
    #[error("failed to submit runtime report to hosted control plane: {0}")]
    Submit(#[source] ControlPlaneClientError),
}

pub async fn report_once(
    kube_client: Client,
    control_plane: &ControlPlaneClient,
    state: &mut ReportingState,
) -> Result<ReportingOutcome, ReportingError> {
    let mut pending_state = state.clone();
    let reported_at = OffsetDateTime::now_utc();
    let agents: Api<Agent> = Api::all(kube_client.clone());
    let tasks: Api<AgentTask> = Api::all(kube_client.clone());
    let agent_list = agents
        .list(&ListParams::default())
        .await
        .map_err(ReportingError::ListAgents)?;
    let task_list = tasks
        .list(&ListParams::default())
        .await
        .map_err(ReportingError::ListTasks)?;

    let mut report = RuntimeReportRequest {
        source: control_plane.runtime_report_source(),
        reported_at,
        quota_snapshots: Vec::new(),
        task_execution_summaries: Vec::new(),
        audit_events: Vec::new(),
        pending_approvals: Vec::new(),
    };

    let mut agent_history_configs: BTreeMap<String, Option<HistoryConfig>> = BTreeMap::new();
    for agent in &agent_list.items {
        let Some(namespace) = agent.namespace() else {
            continue;
        };
        let key = agent_key(&namespace, &agent.name_any());
        agent_history_configs.insert(key.clone(), agent.spec.history_config.clone());
        report
            .quota_snapshots
            .push(build_agent_snapshot(agent, &namespace, reported_at).await);
        report.audit_events.extend(agent_transition_audits(
            agent,
            &namespace,
            reported_at,
            &mut pending_state,
        ));
    }

    for task in &task_list.items {
        if let Some(approval) = build_pending_approval(task) {
            report.pending_approvals.push(approval);
        }
        let Some(summary) =
            build_task_summary(task, &kube_client, &agent_history_configs, reported_at).await
        else {
            continue;
        };
        if let Some(audit) = task_enforcement_audit(task, &summary, reported_at, &mut pending_state)
        {
            report.audit_events.push(audit);
        }
        report.task_execution_summaries.push(summary);
    }

    let outcome = ReportingOutcome {
        quota_snapshots: report.quota_snapshots.len(),
        task_execution_summaries: report.task_execution_summaries.len(),
        audit_events: report.audit_events.len(),
        pending_approvals: report.pending_approvals.len(),
    };
    if outcome.quota_snapshots == 0
        && outcome.task_execution_summaries == 0
        && outcome.audit_events == 0
        && outcome.pending_approvals == 0
    {
        return Ok(outcome);
    }

    control_plane
        .report_runtime(&report)
        .await
        .map_err(ReportingError::Submit)?;
    *state = pending_state;
    Ok(outcome)
}

fn agent_transition_audits(
    agent: &Agent,
    namespace: &str,
    occurred_at: OffsetDateTime,
    state: &mut ReportingState,
) -> Vec<RuntimeAuditEvent> {
    let agent_name = agent.name_any();
    let key = agent_key(namespace, &agent_name);
    let current_status = agent
        .status
        .as_ref()
        .and_then(|status| status.budget_status.clone());
    let previous_status =
        remember_agent_budget_status(state, key, current_status.clone()).flatten();

    match (previous_status, current_status) {
        (Some(previous), Some(BudgetStatusValue::Exceeded))
            if previous != BudgetStatusValue::Exceeded =>
        {
            vec![RuntimeAuditEvent {
                actor_type: "operator".to_string(),
                actor_id: None,
                event_type: "runtime.budget_exceeded".to_string(),
                outcome: "exceeded".to_string(),
                target: RuntimeAuditTargetIdentity {
                    kind: "Agent".to_string(),
                    namespace: Some(namespace.to_string()),
                    name: Some(agent_name),
                },
                payload: serde_json::json!({
                    "budgetStatus": "exceeded",
                    "action": budget_action_name(agent.spec.budget.as_ref().and_then(|budget| budget.action.as_ref())),
                }),
                occurred_at,
            }]
        }
        (Some(BudgetStatusValue::Exceeded), Some(BudgetStatusValue::Ok)) => {
            vec![RuntimeAuditEvent {
                actor_type: "operator".to_string(),
                actor_id: None,
                event_type: "runtime.budget_recovered".to_string(),
                outcome: "recovered".to_string(),
                target: RuntimeAuditTargetIdentity {
                    kind: "Agent".to_string(),
                    namespace: Some(namespace.to_string()),
                    name: Some(agent_name),
                },
                payload: serde_json::json!({
                    "budgetStatus": "ok",
                }),
                occurred_at,
            }]
        }
        _ => Vec::new(),
    }
}

async fn build_agent_snapshot(
    agent: &Agent,
    namespace: &str,
    captured_at: OffsetDateTime,
) -> RuntimeQuotaSnapshot {
    let usage = agent
        .status
        .as_ref()
        .and_then(|status| status.token_usage.as_ref());
    let current_tokens = usage
        .and_then(|u| i64::try_from(u.total_tokens).ok())
        .unwrap_or(0);
    let current_cost_microdollars = usage
        .and_then(|u| i64::try_from(u.total_cost_microdollars).ok())
        .unwrap_or(0);
    let current_cost_usd = current_cost_microdollars as f64 / 1_000_000.0;
    let budget_status_value = agent
        .status
        .as_ref()
        .and_then(|status| status.budget_status.clone());
    let exceeded = budget_status_value == Some(BudgetStatusValue::Exceeded);
    let budget_status = budget_status_value.map(|s| s.to_string());

    RuntimeQuotaSnapshot {
        agent: RuntimeAgentIdentity {
            namespace: namespace.to_string(),
            agent_name: agent.name_any(),
        },
        budget: agent.spec.budget.clone(),
        current_tokens,
        current_cost_microdollars,
        current_cost_usd,
        budget_status,
        enforcement_action: exceeded.then(|| {
            budget_action_name(
                agent
                    .spec
                    .budget
                    .as_ref()
                    .and_then(|budget| budget.action.as_ref()),
            )
        }),
        enforcement_reason: exceeded
            .then(|| {
                agent
                    .status
                    .as_ref()
                    .and_then(|status| status.message.clone())
            })
            .flatten(),
        source_kind: "agent-status".to_string(),
        source_ref: agent.metadata.resource_version.clone(),
        captured_at,
    }
}

async fn build_task_summary(
    task: &AgentTask,
    kube_client: &Client,
    agent_history_configs: &BTreeMap<String, Option<HistoryConfig>>,
    captured_at: OffsetDateTime,
) -> Option<RuntimeTaskExecutionSummary> {
    let namespace = task.namespace()?;
    let status = task.status.as_ref()?;
    match status.phase.as_ref()? {
        TaskPhase::Succeeded | TaskPhase::Failed => {}
        _ => return None,
    }

    let history_ref = status.history_ref.as_ref()?.trim().to_string();
    if history_ref.is_empty() {
        return None;
    }

    let agent_key = agent_key(&namespace, &task.spec.agent_ref);
    let history_config = agent_history_configs
        .get(&agent_key)
        .and_then(|config| config.as_ref());
    let history = load_terminal_history_summary_for_namespace(
        kube_client,
        &namespace,
        Some(&history_ref),
        history_config,
    )
    .await;
    let attempt = history
        .as_ref()
        .map(|summary| summary.attempt)
        .unwrap_or(status.attempts);
    let run_count = status
        .run_count
        .or_else(|| history.as_ref().map(|summary| summary.run_count))
        .unwrap_or(1);
    let recovery_detail = status.message.clone().or_else(|| {
        history
            .as_ref()
            .and_then(|summary| summary.enforcement_reason.clone())
    });

    Some(RuntimeTaskExecutionSummary {
        task: RuntimeTaskExecutionIdentity {
            namespace,
            agent_name: task.spec.agent_ref.clone(),
            task_name: task.name_any(),
            history_ref,
            attempt: attempt as i32,
        },
        approval_decision_id: approval_decision_id(task),
        last_run_cost_usd: status
            .last_run_cost
            .or_else(|| history.as_ref().map(|summary| summary.last_run_cost)),
        last_run_duration_secs: status.last_run_duration_secs.or_else(|| {
            history
                .as_ref()
                .map(|summary| summary.last_run_duration_secs)
        }),
        run_count: run_count as i32,
        recovery: RuntimeRecoverySummary {
            mode: history_config
                .and_then(|config| config.recovery_mode.as_ref().map(|m| m.to_string())),
            detail: recovery_detail,
        },
        budget: RuntimeBudgetUsageSummary {
            tokens_used: history
                .as_ref()
                .and_then(|summary| summary.budget_tokens_used),
            cost_used_usd: history
                .as_ref()
                .and_then(|summary| summary.budget_cost_used_usd),
            budget_action: history
                .as_ref()
                .and_then(|summary| summary.budget_action.clone()),
        },
        summary_timestamp: history
            .as_ref()
            .map(|summary| summary.summary_timestamp)
            .unwrap_or(captured_at),
        captured_at,
    })
}

fn task_enforcement_audit(
    task: &AgentTask,
    summary: &RuntimeTaskExecutionSummary,
    occurred_at: OffsetDateTime,
    state: &mut ReportingState,
) -> Option<RuntimeAuditEvent> {
    let recovery_detail = summary
        .recovery
        .detail
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let budget_action = summary.budget.budget_action.clone();
    let enforcement_reason = budget_action.clone().or_else(|| {
        (recovery_detail.contains("budget")
            || recovery_detail.contains("quota")
            || recovery_detail.contains("denied")
            || recovery_detail.contains("rejected"))
        .then_some(summary.recovery.detail.clone().unwrap_or_default())
    })?;

    let key = task_enforcement_key(summary);
    if !remember_task_enforcement_audit(state, key) {
        return None;
    }

    Some(RuntimeAuditEvent {
        actor_type: "operator".to_string(),
        actor_id: None,
        event_type: "runtime.task_enforcement".to_string(),
        outcome: "reported".to_string(),
        target: RuntimeAuditTargetIdentity {
            kind: "AgentTask".to_string(),
            namespace: task.namespace(),
            name: Some(task.name_any()),
        },
        payload: serde_json::json!({
            "historyRef": summary.task.history_ref,
            "approvalDecisionId": summary.approval_decision_id,
            "budgetAction": budget_action,
            "reason": enforcement_reason,
            "attempt": summary.task.attempt,
            "runCount": summary.run_count,
        }),
        occurred_at,
    })
}

fn budget_action_name(action: Option<&BudgetAction>) -> String {
    match action {
        Some(BudgetAction::Alert) => "alert".to_string(),
        Some(BudgetAction::Throttle) => "throttle".to_string(),
        Some(BudgetAction::Pause) | None => "pause".to_string(),
    }
}

fn agent_key(namespace: &str, agent_name: &str) -> String {
    format!("{namespace}/{agent_name}")
}

fn task_enforcement_key(summary: &RuntimeTaskExecutionSummary) -> String {
    format!(
        "{}/{}/{}:{}",
        summary.task.namespace,
        summary.task.agent_name,
        summary.task.task_name,
        summary.task.attempt
    )
}

fn approval_decision_id(task: &AgentTask) -> Option<Uuid> {
    task.annotations()
        .get("hiveplane.dev/decision-id")
        .and_then(|value| Uuid::parse_str(value).ok())
}

/// Build a `RuntimePendingApproval` for tasks currently in `AwaitingApproval` phase.
/// Returns `None` for tasks in any other phase, or if required metadata is absent.
fn build_pending_approval(task: &AgentTask) -> Option<RuntimePendingApproval> {
    let status = task.status.as_ref()?;
    match status.phase.as_ref()? {
        TaskPhase::AwaitingApproval => {}
        _ => return None,
    }
    let namespace = task.namespace()?;
    let creation_ts = task.creation_timestamp()?;
    let requested_at = time::OffsetDateTime::from_unix_timestamp(creation_ts.0.as_second())
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);

    let (approvers, timeout) = task
        .spec
        .approval
        .as_ref()
        .map(|p| (p.approvers.clone(), p.timeout.clone()))
        .unwrap_or_default();

    let prompt = task.spec.input.prompt.as_str();
    let preview_chars = prompt
        .char_indices()
        .nth(200)
        .map(|(i, _)| i)
        .unwrap_or(prompt.len());
    let prompt_preview = prompt[..preview_chars].to_string();

    Some(RuntimePendingApproval {
        namespace,
        name: task.name_any(),
        agent_ref: task.spec.agent_ref.clone(),
        prompt_initiator: task
            .annotations()
            .get("hiveplane.dev/requested-by")
            .cloned(),
        approvers,
        timeout,
        prompt_preview,
        requested_at,
    })
}

fn remember_agent_budget_status(
    state: &mut ReportingState,
    key: String,
    value: Option<BudgetStatusValue>,
) -> Option<Option<BudgetStatusValue>> {
    let previous = state.agent_budget_status.insert(key, value);
    while state.agent_budget_status.len() > MAX_TRACKED_AGENT_BUDGET_STATUSES {
        let Some(first_key) = state.agent_budget_status.keys().next().cloned() else {
            break;
        };
        state.agent_budget_status.remove(&first_key);
    }
    previous
}

fn remember_task_enforcement_audit(state: &mut ReportingState, key: String) -> bool {
    let inserted = state.task_enforcement_audit_seen.insert(key);
    while state.task_enforcement_audit_seen.len() > MAX_TRACKED_TASK_ENFORCEMENT_AUDITS {
        let Some(first_key) = state.task_enforcement_audit_seen.iter().next().cloned() else {
            break;
        };
        state.task_enforcement_audit_seen.remove(&first_key);
    }
    inserted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_key_is_stable() {
        assert_eq!(agent_key("default", "agent-a"), "default/agent-a");
    }

    #[test]
    fn budget_action_defaults_to_pause() {
        assert_eq!(budget_action_name(None), "pause");
        assert_eq!(budget_action_name(Some(&BudgetAction::Alert)), "alert");
    }

    #[test]
    fn pending_approval_carries_request_initiator_annotation() {
        let task: AgentTask = serde_json::from_value(serde_json::json!({
            "apiVersion": "hiveplane.dev/v1alpha1",
            "kind": "AgentTask",
            "metadata": {
                "name": "task-a",
                "namespace": "default",
                "creationTimestamp": "1970-01-01T00:00:00Z",
                "annotations": {
                    "hiveplane.dev/requested-by": "platform@example.com"
                }
            },
            "spec": {
                "agentRef": "agent-a",
                "input": { "prompt": "run" }
            },
            "status": {
                "phase": "AwaitingApproval"
            }
        }))
        .expect("task should deserialize");

        let approval = build_pending_approval(&task).expect("approval should be reported");

        assert_eq!(
            approval.prompt_initiator.as_deref(),
            Some("platform@example.com")
        );
    }

    #[test]
    fn approval_decision_id_reads_valid_task_annotation() {
        let task: AgentTask = serde_json::from_value(serde_json::json!({
            "apiVersion": "hiveplane.dev/v1alpha1",
            "kind": "AgentTask",
            "metadata": {
                "name": "task-a",
                "namespace": "default",
                "annotations": {
                    "hiveplane.dev/decision-id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"
                }
            },
            "spec": {
                "agentRef": "agent-a",
                "input": { "prompt": "run" }
            }
        }))
        .expect("task should deserialize");

        assert_eq!(
            approval_decision_id(&task),
            Some(uuid::Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap())
        );
    }

    #[test]
    fn task_enforcement_key_uses_full_task_identity() {
        let summary = RuntimeTaskExecutionSummary {
            task: RuntimeTaskExecutionIdentity {
                namespace: "ns".to_string(),
                agent_name: "agent".to_string(),
                task_name: "task".to_string(),
                history_ref: "ns/agent/task/".to_string(),
                attempt: 2,
            },
            approval_decision_id: None,
            last_run_cost_usd: None,
            last_run_duration_secs: None,
            run_count: 1,
            recovery: RuntimeRecoverySummary {
                mode: None,
                detail: None,
            },
            budget: RuntimeBudgetUsageSummary {
                tokens_used: None,
                cost_used_usd: None,
                budget_action: None,
            },
            summary_timestamp: OffsetDateTime::UNIX_EPOCH,
            captured_at: OffsetDateTime::UNIX_EPOCH,
        };

        assert_eq!(task_enforcement_key(&summary), "ns/agent/task:2");
    }

    #[test]
    fn task_enforcement_audit_carries_approval_decision_id() {
        let task: AgentTask = serde_json::from_value(serde_json::json!({
            "apiVersion": "hiveplane.dev/v1alpha1",
            "kind": "AgentTask",
            "metadata": {
                "name": "task-a",
                "namespace": "default"
            },
            "spec": {
                "agentRef": "agent-a",
                "input": { "prompt": "run" }
            }
        }))
        .expect("task should deserialize");
        let summary = RuntimeTaskExecutionSummary {
            task: RuntimeTaskExecutionIdentity {
                namespace: "default".to_string(),
                agent_name: "agent-a".to_string(),
                task_name: "task-a".to_string(),
                history_ref: "default/agent-a/task-a/1.jsonl".to_string(),
                attempt: 1,
            },
            approval_decision_id: Some(
                uuid::Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap(),
            ),
            last_run_cost_usd: None,
            last_run_duration_secs: None,
            run_count: 1,
            recovery: RuntimeRecoverySummary {
                mode: None,
                detail: Some("budget denied".to_string()),
            },
            budget: RuntimeBudgetUsageSummary {
                tokens_used: None,
                cost_used_usd: None,
                budget_action: Some("pause".to_string()),
            },
            summary_timestamp: OffsetDateTime::UNIX_EPOCH,
            captured_at: OffsetDateTime::UNIX_EPOCH,
        };
        let mut state = ReportingState::default();

        let audit = task_enforcement_audit(&task, &summary, OffsetDateTime::UNIX_EPOCH, &mut state)
            .expect("audit should be emitted");

        assert_eq!(
            audit.payload["approvalDecisionId"],
            serde_json::json!("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb")
        );
    }

    #[test]
    fn remember_agent_budget_status_evicts_oldest_keys() {
        let mut state = ReportingState::default();
        for idx in 0..=MAX_TRACKED_AGENT_BUDGET_STATUSES {
            let key = format!("ns/agent-{idx}");
            remember_agent_budget_status(&mut state, key, Some(BudgetStatusValue::Ok));
        }

        assert_eq!(
            state.agent_budget_status.len(),
            MAX_TRACKED_AGENT_BUDGET_STATUSES
        );
        assert!(!state.agent_budget_status.contains_key("ns/agent-0"));
    }

    #[test]
    fn remember_task_enforcement_audit_evicts_oldest_keys() {
        let mut state = ReportingState::default();
        for idx in 0..=MAX_TRACKED_TASK_ENFORCEMENT_AUDITS {
            remember_task_enforcement_audit(&mut state, format!("task-{idx}"));
        }

        assert_eq!(
            state.task_enforcement_audit_seen.len(),
            MAX_TRACKED_TASK_ENFORCEMENT_AUDITS
        );
        assert!(!state.task_enforcement_audit_seen.contains("task-0"));
    }
}
