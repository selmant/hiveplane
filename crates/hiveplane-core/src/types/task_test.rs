use super::*;
use serde_json::json;

fn input(prompt: &str) -> TaskInput {
    TaskInput {
        prompt: prompt.to_string(),
        config_map_ref: Some("task-context".to_string()),
    }
}

#[test]
fn task_spec_roundtrip_without_dependencies() {
    let spec = AgentTaskSpec {
        agent_ref: "research-agent".to_string(),
        input: input("Research recent incidents"),
        timeout: Some("10m".to_string()),
        retries: Some(2),
        approval: None,
    };

    let round_tripped: AgentTaskSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap())
        .expect("task spec should round-trip");

    assert_eq!(round_tripped.agent_ref, "research-agent");
    assert_eq!(round_tripped.input.prompt, "Research recent incidents");
    assert_eq!(round_tripped.retries, Some(2));
}

#[test]
fn task_spec_deserializes_minimal_shape() {
    let spec: AgentTaskSpec = serde_json::from_value(json!({
        "agentRef": "agent-a",
        "input": {
            "prompt": "run"
        }
    }))
    .expect("minimal task spec should parse");

    assert_eq!(spec.agent_ref, "agent-a");
    assert_eq!(spec.input.prompt, "run");
    assert!(spec.timeout.is_none());
    assert!(spec.retries.is_none());
}

#[test]
fn task_status_serializes_camel_case_fields() {
    let status = AgentTaskStatus {
        phase: Some(TaskPhase::Running),
        message: Some("assigned".to_string()),
        assigned_pod: Some("agent-a-0".to_string()),
        attempts: 1,
        start_time: Some("12345".to_string()),
        completion_time: None,
        history_ref: Some("default/agent-a/task-a/".to_string()),
        last_run_cost: Some(0.42),
        last_run_duration_secs: Some(3.5),
        run_count: Some(1),
    };

    let value = serde_json::to_value(status).expect("task status should serialize");
    assert!(value.get("assignedPod").is_some());
    assert!(value.get("startTime").is_some());
    assert!(value.get("lastRunCost").is_some());
    assert!(value.get("runCount").is_some());
}

#[test]
fn task_phase_values_remain_stable() {
    assert_eq!(
        serde_json::to_value(TaskPhase::Pending).unwrap(),
        json!("Pending")
    );
    assert_eq!(
        serde_json::to_value(TaskPhase::Running).unwrap(),
        json!("Running")
    );
    assert_eq!(
        serde_json::to_value(TaskPhase::Succeeded).unwrap(),
        json!("Succeeded")
    );
    assert_eq!(
        serde_json::to_value(TaskPhase::Failed).unwrap(),
        json!("Failed")
    );
    assert_eq!(
        serde_json::to_value(TaskPhase::AwaitingApproval).unwrap(),
        json!("AwaitingApproval")
    );
}

#[test]
fn task_crd_metadata_stays_stable() {
    use kube::{CustomResourceExt, Resource};

    assert_eq!(AgentTask::group(&()), "hiveplane.dev");
    assert_eq!(AgentTask::version(&()), "v1alpha1");
    assert_eq!(AgentTask::kind(&()), "AgentTask");
    assert_eq!(AgentTask::plural(&()), "agenttasks");

    let crd = AgentTask::crd();
    let json = serde_json::to_value(&crd).expect("crd should serialize");
    assert_eq!(json["spec"]["names"]["shortNames"][0], "at");
    assert!(json["spec"]["versions"][0]["schema"]["openAPIV3Schema"]["properties"]["spec"]
        ["properties"]
        .get("output")
        .is_none());
}
