use std::collections::BTreeMap;

use hiveplane_core::types::agent::Agent;
use k8s_openapi::api::core::v1::ServiceAccount;
use k8s_openapi::api::rbac::v1::{PolicyRule, Role, RoleBinding, RoleRef, Subject};
use k8s_openapi::apimachinery::pkg::apis::meta::v1::{ObjectMeta, OwnerReference};
use kube::{Resource, ResourceExt};

/// Derives the per-Agent ServiceAccount name from the agent name.
pub fn agent_sa_name(agent_name: &str) -> String {
    format!("hiveplane-agent-{agent_name}")
}

fn agent_labels(agent_name: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            "app.kubernetes.io/managed-by".to_string(),
            "hiveplane-operator".to_string(),
        ),
        ("hiveplane.dev/agent".to_string(), agent_name.to_string()),
    ])
}

fn owner_ref(agent: &Agent, agent_name: &str) -> OwnerReference {
    OwnerReference {
        api_version: Agent::api_version(&()).to_string(),
        kind: Agent::kind(&()).to_string(),
        name: agent_name.to_string(),
        uid: agent.metadata.uid.clone().unwrap_or_default(),
        controller: Some(true),
        block_owner_deletion: Some(true),
    }
}

/// Build a zero-permission ServiceAccount scoped to this Agent.
/// Owned by the Agent so it is GC'd on deletion.
pub fn build_service_account(agent: &Agent, namespace: &str) -> ServiceAccount {
    let agent_name = agent.name_any();
    ServiceAccount {
        metadata: ObjectMeta {
            name: Some(agent_sa_name(&agent_name)),
            namespace: Some(namespace.to_string()),
            labels: Some(agent_labels(&agent_name)),
            owner_references: Some(vec![owner_ref(agent, &agent_name)]),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Build the minimal Role needed by the proxy/runtime paths today: read pod
/// assignment annotations, report task completion through pod annotations, read
/// task input/recovery ConfigMaps, and patch AgentTask status metrics. Keep
/// this aligned with actual proxy behavior.
pub fn build_role(agent: &Agent, namespace: &str) -> Role {
    let agent_name = agent.name_any();
    Role {
        metadata: ObjectMeta {
            name: Some(agent_sa_name(&agent_name)),
            namespace: Some(namespace.to_string()),
            labels: Some(agent_labels(&agent_name)),
            owner_references: Some(vec![owner_ref(agent, &agent_name)]),
            ..Default::default()
        },
        rules: Some(vec![
            PolicyRule {
                api_groups: Some(vec!["".to_string()]),
                resources: Some(vec!["pods".to_string()]),
                verbs: vec!["get".to_string(), "patch".to_string()],
                ..Default::default()
            },
            PolicyRule {
                api_groups: Some(vec!["".to_string()]),
                resources: Some(vec!["configmaps".to_string()]),
                verbs: vec!["get".to_string()],
                ..Default::default()
            },
            PolicyRule {
                api_groups: Some(vec!["hiveplane.dev".to_string()]),
                resources: Some(vec!["agenttasks/status".to_string()]),
                verbs: vec!["patch".to_string()],
                ..Default::default()
            },
        ]),
    }
}

/// Build a RoleBinding that attaches the agent Role to the agent ServiceAccount.
pub fn build_role_binding(agent: &Agent, namespace: &str) -> RoleBinding {
    let agent_name = agent.name_any();
    let sa_name = agent_sa_name(&agent_name);
    RoleBinding {
        metadata: ObjectMeta {
            name: Some(sa_name.clone()),
            namespace: Some(namespace.to_string()),
            labels: Some(agent_labels(&agent_name)),
            owner_references: Some(vec![owner_ref(agent, &agent_name)]),
            ..Default::default()
        },
        role_ref: RoleRef {
            api_group: "rbac.authorization.k8s.io".to_string(),
            kind: "Role".to_string(),
            name: sa_name.clone(),
        },
        subjects: Some(vec![Subject {
            kind: "ServiceAccount".to_string(),
            name: sa_name,
            namespace: Some(namespace.to_string()),
            ..Default::default()
        }]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hiveplane_core::types::agent::{AgentRuntime, AgentSpec, AgentTemplateSpec};

    fn make_agent(name: &str) -> Agent {
        let mut agent = Agent::new(
            name,
            AgentSpec {
                template: AgentTemplateSpec {
                    image: "test:latest".to_string(),
                    runtime: AgentRuntime::Python,
                    model: None,
                    resources: None,
                    security_context: None,
                },
                scaling: None,
                scheduling: None,
                budget: None,
                history_config: None,
                safety: None,
            },
        );
        agent.metadata.uid = Some("test-uid-abc".to_string());
        agent
    }

    #[test]
    fn agent_sa_name_prefixes_with_hiveplane_agent() {
        assert_eq!(agent_sa_name("my-agent"), "hiveplane-agent-my-agent");
        assert_eq!(agent_sa_name("x"), "hiveplane-agent-x");
    }

    #[test]
    fn service_account_has_correct_name_and_owner_ref() {
        let agent = make_agent("research-agent");
        let sa = build_service_account(&agent, "default");
        assert_eq!(
            sa.metadata.name.as_deref(),
            Some("hiveplane-agent-research-agent")
        );
        assert_eq!(sa.metadata.namespace.as_deref(), Some("default"));
        let refs = sa.metadata.owner_references.as_ref().unwrap();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "research-agent");
        assert_eq!(refs[0].uid, "test-uid-abc");
        assert_eq!(refs[0].controller, Some(true));
    }

    #[test]
    fn role_has_minimal_rules() {
        let agent = make_agent("research-agent");
        let role = build_role(&agent, "default");
        let rules = role.rules.as_ref().unwrap();
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0].api_groups.as_deref(), Some(&["".to_string()][..]));
        assert_eq!(
            rules[0].resources.as_deref(),
            Some(&["pods".to_string()][..])
        );
        assert_eq!(rules[0].verbs, vec!["get".to_string(), "patch".to_string()]);

        assert_eq!(rules[1].api_groups.as_deref(), Some(&["".to_string()][..]));
        assert_eq!(
            rules[1].resources.as_deref(),
            Some(&["configmaps".to_string()][..])
        );
        assert_eq!(rules[1].verbs, vec!["get".to_string()]);

        assert_eq!(
            rules[2].api_groups.as_deref(),
            Some(&["hiveplane.dev".to_string()][..])
        );
        assert_eq!(
            rules[2].resources.as_deref(),
            Some(&["agenttasks/status".to_string()][..])
        );
        assert_eq!(rules[2].verbs, vec!["patch".to_string()]);
    }

    #[test]
    fn role_binding_references_correct_role_and_sa() {
        let agent = make_agent("research-agent");
        let rb = build_role_binding(&agent, "default");
        let sa_name = "hiveplane-agent-research-agent";
        assert_eq!(rb.role_ref.name, sa_name);
        assert_eq!(rb.role_ref.kind, "Role");
        let subjects = rb.subjects.as_ref().unwrap();
        assert_eq!(subjects.len(), 1);
        assert_eq!(subjects[0].name, sa_name);
        assert_eq!(subjects[0].kind, "ServiceAccount");
    }
}
