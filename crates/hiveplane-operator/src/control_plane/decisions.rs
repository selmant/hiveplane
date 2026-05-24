use hiveplane_core::types::{agent::Agent, task::AgentTask};
use kube::{
    Api, Client, ResourceExt,
    api::{Patch, PatchParams},
};
use serde_json::json;
use std::future::Future;
use tracing::{info, warn};

use super::client::{
    ControlPlaneClient, ControlPlaneClientError, PendingDecision, TaskDecisionAction,
};

const ANNOTATION_APPROVED_BY: &str = "hiveplane.dev/approved-by";
const ANNOTATION_REJECTED_BY: &str = "hiveplane.dev/rejected-by";
const ANNOTATION_REJECTION_REASON: &str = "hiveplane.dev/rejection-reason";
const ANNOTATION_DECISION_ID: &str = "hiveplane.dev/decision-id";
const ANNOTATION_PAUSED: &str = "hiveplane.dev/paused";
const PATCH_MANAGER: &str = "hiveplane-operator";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionsOutcome {
    pub fetched: usize,
    pub applied: usize,
    pub failed: usize,
}

fn advance_cursor_after_ack(current: i64, revision: i64, acked: bool) -> i64 {
    if acked && revision > current {
        revision
    } else {
        current
    }
}

/// Pull pending decisions from the SaaS and apply them as annotation patches in the cluster.
/// Returns the new cursor (max revision seen this tick), or the old cursor on fetch error.
pub async fn apply_once(
    kube_client: Client,
    control_plane: &ControlPlaneClient,
    cursor: &mut i64,
) -> Result<DecisionsOutcome, ControlPlaneClientError> {
    let response = control_plane.fetch_decisions(*cursor).await?;
    let outcome = apply_fetched_decisions(
        response.decisions,
        *cursor,
        |decision| {
            let kube_client = kube_client.clone();
            async move { apply_decision(kube_client, &decision).await }
        },
        |decision_id, apply_error| async move {
            control_plane
                .report_decision_applied(decision_id, apply_error.as_deref())
                .await
        },
    )
    .await;

    *cursor = outcome.1;
    Ok(outcome.0)
}

async fn apply_fetched_decisions<ApplyFn, ApplyFut, AckFn, AckFut, ApplyErr, AckErr>(
    decisions: Vec<PendingDecision>,
    cursor: i64,
    apply_fn: ApplyFn,
    ack_fn: AckFn,
) -> (DecisionsOutcome, i64)
where
    ApplyFn: Fn(PendingDecision) -> ApplyFut,
    ApplyFut: Future<Output = Result<(), ApplyErr>>,
    AckFn: Fn(uuid::Uuid, Option<String>) -> AckFut,
    AckFut: Future<Output = Result<(), AckErr>>,
    ApplyErr: std::fmt::Display,
    AckErr: std::fmt::Display,
{
    let fetched = decisions.len();
    let mut applied = 0_usize;
    let mut failed = 0_usize;
    let mut next_cursor = cursor;

    for decision in decisions {
        let id = decision.id;
        let revision = decision.revision;
        let result = apply_fn(decision.clone()).await;
        match result {
            Ok(()) => {
                info!(
                    decision_id = %id,
                    action = %decision.action.as_str(),
                    kind = %decision.kind,
                    name = %decision.name,
                    namespace = %decision.namespace,
                    "applied decision"
                );
                if let Err(err) = ack_fn(id, None).await {
                    warn!(decision_id = %id, error = %err, "failed to ack applied decision");
                    continue;
                }
                next_cursor = advance_cursor_after_ack(next_cursor, revision, true);
                applied += 1;
            }
            Err(err) => {
                let err_str = err.to_string();
                warn!(
                    decision_id = %id,
                    action = %decision.action.as_str(),
                    error = %err_str,
                    "failed to apply decision"
                );
                if let Err(ack_err) = ack_fn(id, Some(err_str.clone())).await {
                    warn!(decision_id = %id, error = %ack_err, "failed to ack failed decision");
                    continue;
                }
                next_cursor = advance_cursor_after_ack(next_cursor, revision, true);
                failed += 1;
            }
        }
    }

    (
        DecisionsOutcome {
            fetched,
            applied,
            failed,
        },
        next_cursor,
    )
}

async fn apply_decision(
    kube_client: Client,
    decision: &PendingDecision,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let namespace = &decision.namespace;
    let name = &decision.name;
    let params = PatchParams::apply(PATCH_MANAGER);

    match decision.action {
        TaskDecisionAction::Approve => {
            let tasks: Api<AgentTask> = Api::namespaced(kube_client, namespace);
            // Idempotency: skip if already approved
            if let Ok(task) = tasks.get(name).await
                && task.annotations().contains_key(ANNOTATION_APPROVED_BY)
            {
                return Ok(());
            }
            let patch = json!({
                "metadata": { "annotations": approval_annotations(decision) }
            });
            tasks.patch(name, &params, &Patch::Merge(patch)).await?;
        }
        TaskDecisionAction::Reject => {
            let tasks: Api<AgentTask> = Api::namespaced(kube_client, namespace);
            if let Ok(task) = tasks.get(name).await
                && task.annotations().contains_key(ANNOTATION_REJECTED_BY)
            {
                return Ok(());
            }
            let patch = json!({
                "metadata": {
                    "annotations": rejection_annotations(decision)
                }
            });
            tasks.patch(name, &params, &Patch::Merge(patch)).await?;
        }
        TaskDecisionAction::Pause => {
            let agents: Api<Agent> = Api::namespaced(kube_client, namespace);
            let patch = json!({
                "metadata": { "annotations": { ANNOTATION_PAUSED: "true" } }
            });
            agents.patch(name, &params, &Patch::Merge(patch)).await?;
        }
        TaskDecisionAction::Resume => {
            // Remove the paused annotation via strategic merge null value
            let agents: Api<Agent> = Api::namespaced(kube_client, namespace);
            let patch = json!({
                "metadata": { "annotations": { ANNOTATION_PAUSED: null } }
            });
            agents.patch(name, &params, &Patch::Merge(patch)).await?;
        }
    }

    Ok(())
}

fn approval_annotations(decision: &PendingDecision) -> serde_json::Value {
    json!({
        ANNOTATION_APPROVED_BY: &decision.actor_email,
        ANNOTATION_DECISION_ID: decision.id.to_string(),
    })
}

fn rejection_annotations(decision: &PendingDecision) -> serde_json::Value {
    json!({
        ANNOTATION_REJECTED_BY: &decision.actor_email,
        ANNOTATION_REJECTION_REASON: decision.reason.as_deref().unwrap_or(""),
        ANNOTATION_DECISION_ID: decision.id.to_string(),
    })
}

impl TaskDecisionAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Reject => "reject",
            Self::Pause => "pause",
            Self::Resume => "resume",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type AckLog = Arc<Mutex<Vec<(Uuid, Option<String>)>>>;
    use uuid::Uuid;

    #[test]
    fn task_decision_action_round_trips_via_str() {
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
    fn cursor_does_not_advance_without_ack() {
        assert_eq!(advance_cursor_after_ack(7, 9, false), 7);
    }

    #[test]
    fn cursor_advances_after_successful_ack() {
        assert_eq!(advance_cursor_after_ack(7, 9, true), 9);
    }

    #[test]
    fn approval_patch_annotations_include_stable_decision_id() {
        let decision = decision_fixture(8);

        assert_eq!(
            approval_annotations(&decision),
            json!({
                ANNOTATION_APPROVED_BY: "owner@example.com",
                ANNOTATION_DECISION_ID: decision.id.to_string(),
            })
        );
    }

    #[test]
    fn rejection_patch_annotations_include_stable_decision_id() {
        let mut decision = decision_fixture(9);
        decision.action = TaskDecisionAction::Reject;
        decision.reason = Some("not enough context".to_string());

        assert_eq!(
            rejection_annotations(&decision),
            json!({
                ANNOTATION_REJECTED_BY: "owner@example.com",
                ANNOTATION_REJECTION_REASON: "not enough context",
                ANNOTATION_DECISION_ID: decision.id.to_string(),
            })
        );
    }

    fn decision_fixture(revision: i64) -> PendingDecision {
        PendingDecision {
            id: Uuid::new_v4(),
            revision,
            kind: "Agent".to_string(),
            namespace: "default".to_string(),
            name: format!("agent-{revision}"),
            action: TaskDecisionAction::Pause,
            actor_email: "owner@example.com".to_string(),
            reason: None,
        }
    }

    #[tokio::test]
    async fn replay_batch_keeps_cursor_on_ack_failure() {
        let decisions = vec![decision_fixture(8), decision_fixture(9)];
        let failed_ack_id = decisions[1].id;
        let acked: AckLog = Arc::new(Mutex::new(Vec::new()));

        let (outcome, cursor) = apply_fetched_decisions(
            decisions.clone(),
            7,
            |_decision| async { Ok::<(), String>(()) },
            {
                let acked = Arc::clone(&acked);
                move |decision_id, apply_error| {
                    let acked = Arc::clone(&acked);
                    async move {
                        acked
                            .lock()
                            .expect("ack log should lock")
                            .push((decision_id, apply_error));
                        if decision_id == failed_ack_id {
                            Err("network error")
                        } else {
                            Ok(())
                        }
                    }
                }
            },
        )
        .await;

        assert_eq!(outcome.fetched, 2);
        assert_eq!(outcome.applied, 1);
        assert_eq!(outcome.failed, 0);
        assert_eq!(cursor, 8);
        assert_eq!(acked.lock().expect("ack log").len(), 2);
    }

    #[tokio::test]
    async fn replay_batch_advances_cursor_for_acked_failures() {
        let decisions = vec![decision_fixture(11)];

        let (outcome, cursor) = apply_fetched_decisions(
            decisions,
            10,
            |_decision| async { Err::<(), _>("patch rejected") },
            |_decision_id, _apply_error| async { Ok::<(), String>(()) },
        )
        .await;

        assert_eq!(outcome.fetched, 1);
        assert_eq!(outcome.applied, 0);
        assert_eq!(outcome.failed, 1);
        assert_eq!(cursor, 11);
    }
}
