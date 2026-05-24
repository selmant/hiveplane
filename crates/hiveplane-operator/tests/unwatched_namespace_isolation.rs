//! Integration: operator SA cannot list pods in an unwatched namespace, and
//! the webhook does not fire for AgentTasks in an unwatched namespace.

mod live_support;

use live_support::Harness;

#[tokio::test]
#[ignore = "requires running container engine (kind / docker); set HIVEPLANE_LIVE_TESTS=1"]
async fn isolation_for_unwatched_namespaces() {
    let hx = Harness::new()
        .await
        .with_watch_namespaces(&["watched-ns"])
        .install_operator()
        .await;

    hx.create_namespace("watched-ns").await;
    hx.create_namespace("unwatched-ns").await;
    // unwatched-ns intentionally lacks the hiveplane.dev/watched=true label.

    // SAR: operator SA cannot list pods in unwatched-ns
    let can = hx
        .self_subject_access_review_as_operator("list", "", "pods", Some("unwatched-ns"))
        .await;
    assert!(!can, "operator must NOT have list pods in unwatched-ns");

    // Webhook: apply an AgentTask in unwatched-ns. Without the namespaceSelector
    // label, the validating webhook must NOT be invoked.
    let admission_count_before = hx.webhook_admission_count("unwatched-ns").await;
    hx.apply_agent_task("unwatched-ns", "leaky-task").await;
    let admission_count_after = hx.webhook_admission_count("unwatched-ns").await;
    assert_eq!(
        admission_count_before, admission_count_after,
        "webhook should not have been invoked for an AgentTask in an unlabeled ns"
    );
}
