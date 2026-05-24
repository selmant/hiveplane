//! NetworkPolicy construction for agent sandboxing.
//!
//! # DNS refresh model
//!
//! Kubernetes `NetworkPolicy` IPBlock rules only accept CIDRs, not hostnames.
//! When an agent lists hostname `allowedEndpoints` (e.g. `api.openai.com`), this
//! module resolves them at reconcile time and writes the resulting `/32`s
//! into the policy.
//!
//! Freshness therefore depends on how often the agent controller reconciles:
//! every reconcile re-resolves and re-applies the policy via server-side
//! apply. The agent reconcile cadence is pinned at
//! [`AGENT_RECONCILE_INTERVAL`](crate::controllers::agent::AGENT_RECONCILE_INTERVAL)
//! (currently 30s), which bounds the worst-case staleness window for IP
//! churn on cloud endpoints.
//!
//! Known limits:
//! - Endpoints with sub-30s DNS TTLs may briefly point at stale IPs.
//! - Clusters running CNIs with native FQDN policy support (e.g. Cilium)
//!   could skip this dance entirely; that path is not implemented here.
//! - Each reconcile performs the DNS lookup even when IPs have not moved,
//!   so hostname-heavy agents pay that cost every cycle.

use std::collections::BTreeMap;
use std::net::IpAddr;

use hiveplane_core::types::agent::{Agent, AgentSecurityContext, SandboxLevel};
use k8s_openapi::api::networking::v1::{
    IPBlock, NetworkPolicy, NetworkPolicyEgressRule, NetworkPolicyPeer, NetworkPolicyPort,
    NetworkPolicySpec,
};
use k8s_openapi::apimachinery::pkg::apis::meta::v1::{LabelSelector, ObjectMeta, OwnerReference};
use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;
use kube::{Resource, ResourceExt};
use tracing::{info, warn};

/// Determines whether a NetworkPolicy should be created for the given agent.
pub fn needs_network_policy(agent: &Agent) -> bool {
    match &agent.spec.template.security_context {
        Some(ctx) => !matches!(ctx.sandbox_level, SandboxLevel::None),
        // Default sandbox level is Basic, so yes
        None => true,
    }
}

/// Build a NetworkPolicy that restricts agent pod egress based on the agent template's
/// security context.
///
/// The policy targets pods via the `hiveplane.dev/agent` label selector, so it
/// applies to all pods in the agent Deployment.
pub async fn build_network_policy(agent: &Agent, namespace: &str) -> NetworkPolicy {
    let agent_name = agent.name_any();
    let policy_name = format!("agent-{}-netpol", agent_name);

    let security = agent
        .spec
        .template
        .security_context
        .clone()
        .unwrap_or_default();
    let egress_rules = build_egress_rules(&security).await;

    let owner_ref = OwnerReference {
        api_version: Agent::api_version(&()).to_string(),
        kind: Agent::kind(&()).to_string(),
        name: agent_name.clone(),
        uid: agent.metadata.uid.clone().unwrap_or_default(),
        controller: Some(true),
        block_owner_deletion: Some(true),
    };

    NetworkPolicy {
        metadata: ObjectMeta {
            name: Some(policy_name),
            namespace: Some(namespace.to_string()),
            labels: Some(BTreeMap::from([
                (
                    "app.kubernetes.io/managed-by".to_string(),
                    "hiveplane-operator".to_string(),
                ),
                ("hiveplane.dev/agent".to_string(), agent_name.clone()),
            ])),
            owner_references: Some(vec![owner_ref]),
            ..Default::default()
        },
        spec: Some(NetworkPolicySpec {
            // Target pods belonging to this agent
            pod_selector: Some(LabelSelector {
                match_labels: Some(BTreeMap::from([(
                    "hiveplane.dev/agent".to_string(),
                    agent_name,
                )])),
                ..Default::default()
            }),
            // We only restrict egress; ingress is left open by default
            policy_types: Some(vec!["Egress".to_string()]),
            egress: Some(egress_rules),
            ..Default::default()
        }),
    }
}

/// Build egress rules based on the security context.
async fn build_egress_rules(security: &AgentSecurityContext) -> Vec<NetworkPolicyEgressRule> {
    let mut rules = Vec::new();

    // Rule 1: Always allow DNS (UDP+TCP 53), but only to known cluster DNS pods.
    rules.push(dns_egress_rule());

    // Rule 2: Resolve allowed endpoints to IP-based egress rules.
    // There is no implicit cluster-wide egress allow-list anymore; Basic mode
    // must also declare concrete destinations via `allowed_endpoints`.
    if !security.allowed_endpoints.is_empty() {
        let endpoint_rules = resolve_endpoint_rules(&security.allowed_endpoints).await;
        rules.extend(endpoint_rules);
    }

    rules
}

/// Allow DNS resolution (kube-dns / CoreDNS).
fn dns_egress_rule() -> NetworkPolicyEgressRule {
    NetworkPolicyEgressRule {
        ports: Some(vec![
            NetworkPolicyPort {
                protocol: Some("UDP".to_string()),
                port: Some(IntOrString::Int(53)),
                ..Default::default()
            },
            NetworkPolicyPort {
                protocol: Some("TCP".to_string()),
                port: Some(IntOrString::Int(53)),
                ..Default::default()
            },
        ]),
        to: Some(vec![
            NetworkPolicyPeer {
                namespace_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "kubernetes.io/metadata.name".to_string(),
                        "kube-system".to_string(),
                    )])),
                    ..Default::default()
                }),
                pod_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "k8s-app".to_string(),
                        "kube-dns".to_string(),
                    )])),
                    ..Default::default()
                }),
                ..Default::default()
            },
            NetworkPolicyPeer {
                namespace_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "kubernetes.io/metadata.name".to_string(),
                        "kube-system".to_string(),
                    )])),
                    ..Default::default()
                }),
                pod_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "k8s-app".to_string(),
                        "coredns".to_string(),
                    )])),
                    ..Default::default()
                }),
                ..Default::default()
            },
            NetworkPolicyPeer {
                namespace_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "kubernetes.io/metadata.name".to_string(),
                        "kube-system".to_string(),
                    )])),
                    ..Default::default()
                }),
                pod_selector: Some(LabelSelector {
                    match_labels: Some(BTreeMap::from([(
                        "app.kubernetes.io/name".to_string(),
                        "coredns".to_string(),
                    )])),
                    ..Default::default()
                }),
                ..Default::default()
            },
        ]),
    }
}

/// Parse each entry in `allowed_endpoints` and produce egress rules.
///
/// Supports three formats:
/// - CIDR notation: `"10.5.0.0/16"` → used directly as IPBlock
/// - Bare IP: `"1.2.3.4"` → becomes `1.2.3.4/32`
/// - Hostname: `"api.openai.com"` → resolved to IPs via DNS at reconcile time
async fn resolve_endpoint_rules(endpoints: &[String]) -> Vec<NetworkPolicyEgressRule> {
    let mut peers: Vec<NetworkPolicyPeer> = Vec::new();

    for endpoint in endpoints {
        let resolved = resolve_endpoint(endpoint).await;
        for cidr in resolved {
            peers.push(NetworkPolicyPeer {
                ip_block: Some(IPBlock { cidr, except: None }),
                ..Default::default()
            });
        }
    }

    if peers.is_empty() {
        return vec![];
    }

    // Single rule covering all allowed endpoints, any port
    vec![NetworkPolicyEgressRule {
        to: Some(peers),
        ports: None,
    }]
}

/// Resolve a single endpoint entry to one or more CIDRs.
async fn resolve_endpoint(endpoint: &str) -> Vec<String> {
    // Already a CIDR?
    if endpoint.contains('/') {
        return vec![endpoint.to_string()];
    }

    // Bare IP address?
    if let Ok(ip) = endpoint.parse::<IpAddr>() {
        return vec![format!("{}/32", ip)];
    }

    // Strip wildcard prefix for resolution (e.g., "*.openai.com" → "openai.com")
    let hostname = endpoint.trim_start_matches("*.");

    // Hostname → DNS resolution
    match tokio::net::lookup_host(format!("{}:443", hostname)).await {
        Ok(addrs) => {
            let cidrs: Vec<String> = addrs
                .map(|addr| format!("{}/32", addr.ip()))
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();

            if cidrs.is_empty() {
                warn!(
                    endpoint = %endpoint,
                    "DNS resolution returned no addresses"
                );
            } else {
                info!(
                    endpoint = %endpoint,
                    resolved_count = cidrs.len(),
                    "resolved endpoint to IPs"
                );
            }
            cidrs
        }
        Err(e) => {
            warn!(
                endpoint = %endpoint,
                error = %e,
                "failed to resolve endpoint, skipping"
            );
            vec![]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent_fixture(security_context: Option<AgentSecurityContext>) -> Agent {
        Agent::new(
            "agent-a",
            hiveplane_core::types::agent::AgentSpec {
                template: hiveplane_core::types::agent::AgentTemplateSpec {
                    image: "ghcr.io/hiveplane/echo-agent:test".into(),
                    runtime: Default::default(),
                    model: None,
                    resources: None,
                    security_context,
                },
                scaling: None,
                scheduling: None,
                budget: None,
                history_config: None,
                safety: None,
            },
        )
    }

    #[test]
    fn test_needs_network_policy_default() {
        let agent = make_agent_fixture(None);
        // Default sandbox level is Basic → needs policy
        assert!(needs_network_policy(&agent));
    }

    #[test]
    fn test_needs_network_policy_none() {
        let agent = make_agent_fixture(Some(AgentSecurityContext {
            sandbox_level: SandboxLevel::None,
            ..Default::default()
        }));
        assert!(!needs_network_policy(&agent));
    }

    #[test]
    fn test_dns_rule_has_both_protocols() {
        let rule = dns_egress_rule();
        let ports = rule.ports.unwrap();
        assert_eq!(ports.len(), 2);
        assert!(ports.iter().any(|p| p.protocol.as_deref() == Some("UDP")));
        assert!(ports.iter().any(|p| p.protocol.as_deref() == Some("TCP")));
    }

    #[test]
    fn test_dns_rule_targets_cluster_dns_pods() {
        let rule = dns_egress_rule();
        let peers = rule.to.unwrap();
        assert_eq!(peers.len(), 3);
        assert!(peers.iter().all(|peer| peer.namespace_selector.is_some()));
        let pod_selectors: Vec<_> = peers
            .iter()
            .filter_map(|peer| peer.pod_selector.as_ref())
            .collect();
        assert_eq!(pod_selectors.len(), 3);
    }

    #[tokio::test]
    async fn test_resolve_cidr_passthrough() {
        let result = resolve_endpoint("10.0.0.0/16").await;
        assert_eq!(result, vec!["10.0.0.0/16"]);
    }

    #[tokio::test]
    async fn test_resolve_bare_ip() {
        let result = resolve_endpoint("1.2.3.4").await;
        assert_eq!(result, vec!["1.2.3.4/32"]);
    }

    #[tokio::test]
    async fn test_resolve_bogus_hostname() {
        let result = resolve_endpoint("this.host.definitely.does.not.exist.invalid").await;
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_basic_mode_has_no_implicit_cluster_internal_egress() {
        let security = AgentSecurityContext {
            sandbox_level: SandboxLevel::Basic,
            ..Default::default()
        };
        let rules = build_egress_rules(&security).await;
        assert_eq!(rules.len(), 1);
    }

    #[tokio::test]
    async fn test_strict_mode_no_cluster_internal() {
        let security = AgentSecurityContext {
            sandbox_level: SandboxLevel::Strict,
            ..Default::default()
        };
        let rules = build_egress_rules(&security).await;
        // Should have only DNS rule (no allowed endpoints specified)
        assert_eq!(rules.len(), 1);
    }
}
