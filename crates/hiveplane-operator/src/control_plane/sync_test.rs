use super::*;
use serde_json::json;
use uuid::Uuid;

const TEST_COMPANY_ID: &str = "11111111-1111-1111-1111-111111111111";

fn agent_delta() -> DesiredResourceDelta {
    DesiredResourceDelta {
        kind: ManagedResourceKind::Agent,
        namespace: "team-a".to_string(),
        name: "writer-agent".to_string(),
        company_id: Uuid::parse_str(TEST_COMPANY_ID).unwrap(),
        annotations: std::collections::BTreeMap::new(),
        spec: json!({
            "template": {
                "image": "ghcr.io/hiveplane/agent:latest",
                "runtime": "python"
            }
        }),
        desired_revision: 7,
        deleted: false,
    }
}

#[test]
fn apply_operation_routes_agent_delta_to_typed_resource() {
    let operation = SyncOperation::from_delta(&agent_delta()).expect("delta should parse");

    match operation {
        SyncOperation::Apply(resource) => match resource.as_ref() {
            TypedDesiredResource::Agent(resource) => {
                assert_eq!(resource.metadata.name.as_deref(), Some("writer-agent"));
                assert_eq!(resource.metadata.namespace.as_deref(), Some("team-a"));
                assert_eq!(
                    resource.spec.template.image,
                    "ghcr.io/hiveplane/agent:latest"
                );
                assert_eq!(
                    resource
                        .metadata
                        .labels
                        .as_ref()
                        .and_then(|labels| labels.get(COMPANY_ID_LABEL))
                        .map(String::as_str),
                    Some(TEST_COMPANY_ID)
                );
            }
            _ => panic!("expected agent apply operation"),
        },
        _ => panic!("expected agent apply operation"),
    }
}

#[test]
fn apply_operation_projects_desired_annotations_onto_agent_tasks() {
    let delta = DesiredResourceDelta {
        kind: ManagedResourceKind::AgentTask,
        namespace: "team-a".to_string(),
        name: "summarize".to_string(),
        company_id: Uuid::parse_str(TEST_COMPANY_ID).unwrap(),
        annotations: std::collections::BTreeMap::from([(
            "hiveplane.dev/requested-by".to_string(),
            "owner@example.com".to_string(),
        )]),
        spec: json!({
            "agentRef": "writer-agent",
            "input": { "prompt": "Summarize this." },
            "timeout": "10m",
            "retries": 1
        }),
        desired_revision: 8,
        deleted: false,
    };

    let operation = SyncOperation::from_delta(&delta).expect("delta should parse");

    match operation {
        SyncOperation::Apply(resource) => match resource.as_ref() {
            TypedDesiredResource::AgentTask(resource) => {
                assert_eq!(
                    resource
                        .metadata
                        .annotations
                        .as_ref()
                        .and_then(|annotations| annotations.get("hiveplane.dev/requested-by"))
                        .map(String::as_str),
                    Some("owner@example.com")
                );
            }
            _ => panic!("expected task apply operation"),
        },
        _ => panic!("expected task apply operation"),
    }
}

#[test]
fn delete_operation_skips_spec_deserialization_for_tombstones() {
    let delta = DesiredResourceDelta {
        kind: ManagedResourceKind::AgentTask,
        namespace: "team-a".to_string(),
        name: "cleanup".to_string(),
        company_id: Uuid::parse_str(TEST_COMPANY_ID).unwrap(),
        annotations: std::collections::BTreeMap::new(),
        spec: json!({ "not": "a valid task spec" }),
        desired_revision: 11,
        deleted: true,
    };

    let operation = SyncOperation::from_delta(&delta).expect("delete should not deserialize");
    let expected = delta.identity();

    match operation {
        SyncOperation::Delete(identity) => {
            assert_eq!(identity.kind, expected.kind);
            assert_eq!(identity.namespace, expected.namespace);
            assert_eq!(identity.name, expected.name);
        }
        _ => panic!("expected delete operation"),
    }
}

#[test]
fn invalid_spec_returns_deserialize_error() {
    let delta = DesiredResourceDelta {
        spec: json!({}),
        ..agent_delta()
    };

    let error = SyncOperation::from_delta(&delta).expect_err("invalid spec should fail");
    assert!(
        error
            .to_string()
            .contains("failed to deserialize Agent team-a/writer-agent")
    );
}

#[test]
fn report_payloads_match_expected_status_shapes() {
    let identity = DesiredResourceIdentifier {
        kind: ManagedResourceKind::Agent,
        namespace: "team-a".to_string(),
        name: "agent-a".to_string(),
        company_id: Uuid::parse_str(TEST_COMPANY_ID).unwrap(),
    };

    let applied = identity.report_applied(12);
    assert_eq!(applied.status, SyncReportStatus::Applied);
    assert_eq!(applied.error, None);

    let failed = identity.report_failed(12, "boom".to_string());
    assert_eq!(failed.status, SyncReportStatus::Failed);
    assert_eq!(failed.error.as_deref(), Some("boom"));
}
