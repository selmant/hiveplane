use std::time::{SystemTime, UNIX_EPOCH};

use hiveplane_core::types::agent::Agent;
use k8s_openapi::api::batch::v1::{Job, JobSpec};
use k8s_openapi::api::core::v1::{
    Container, EnvVar, EnvVarSource, ObjectFieldSelector, PodSpec, PodTemplateSpec,
    SecretKeySelector,
};
use k8s_openapi::apimachinery::pkg::apis::meta::v1::{ObjectMeta, OwnerReference};
use kube::{Resource, ResourceExt};

/// Build the Job manifest the operator applies for an Agent history-cleanup run.
/// The cleanup container is the same operator binary, invoked with
/// `--mode=history-cleanup`. AWS credentials are injected via explicit
/// secretKeyRef entries so kubelet resolves hyphenated Secret keys correctly.
/// The operator also embeds TTL and bucket as plain env vars so the cleanup
/// pod needs no Kubernetes API access.
pub fn build_job_manifest(agent: &Agent, secret_name: &str, image: &str, ttl: &str, bucket: &str) -> Job {
    let agent_name = agent.name_any();
    let namespace = agent.namespace().unwrap_or_default();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Job {
        metadata: ObjectMeta {
            name: Some(format!("hiveplane-history-cleanup-{agent_name}-{ts}")),
            namespace: Some(namespace),
            owner_references: Some(vec![OwnerReference {
                api_version: Agent::api_version(&()).to_string(),
                kind: Agent::kind(&()).to_string(),
                name: agent_name.clone(),
                uid: agent.metadata.uid.clone().unwrap_or_default(),
                controller: Some(true),
                block_owner_deletion: Some(true),
            }]),
            ..Default::default()
        },
        spec: Some(JobSpec {
            backoff_limit: Some(3),
            template: PodTemplateSpec {
                metadata: None,
                spec: Some(PodSpec {
                    service_account_name: Some(format!("hiveplane-agent-{agent_name}")),
                    automount_service_account_token: Some(false),
                    restart_policy: Some("OnFailure".to_string()),
                    containers: vec![Container {
                        name: "history-cleanup".to_string(),
                        image: Some(image.to_string()),
                        args: Some(vec![
                            "--mode=history-cleanup".to_string(),
                            format!("--agent={agent_name}"),
                        ]),
                        env: Some(vec![
                            EnvVar {
                                name: "HIVEPLANE_AGENT_NAMESPACE".to_string(),
                                value_from: Some(EnvVarSource {
                                    field_ref: Some(ObjectFieldSelector {
                                        field_path: "metadata.namespace".to_string(),
                                        ..Default::default()
                                    }),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            },
                            // Plain values baked in by the operator at job creation time
                            EnvVar {
                                name: "HIVEPLANE_CLEANUP_TTL".to_string(),
                                value: Some(ttl.to_string()),
                                ..Default::default()
                            },
                            EnvVar {
                                name: "HIVEPLANE_CLEANUP_BUCKET".to_string(),
                                value: Some(bucket.to_string()),
                                ..Default::default()
                            },
                            // AWS creds via explicit secretKeyRef (hyphenated keys, so envFrom doesn't work)
                            secret_key_env("AWS_ACCESS_KEY_ID",     secret_name, "access-key-id",     false),
                            secret_key_env("AWS_SECRET_ACCESS_KEY", secret_name, "secret-access-key", false),
                            secret_key_env("AWS_DEFAULT_REGION",    secret_name, "region",            true),
                            secret_key_env("AWS_ENDPOINT_URL",      secret_name, "endpoint-url",      true),
                            secret_key_env("AWS_ALLOW_HTTP",        secret_name, "allow-http",        true),
                        ]),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            },
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn secret_key_env(name: &str, secret_name: &str, key: &str, optional: bool) -> EnvVar {
    EnvVar {
        name: name.to_string(),
        value_from: Some(EnvVarSource {
            secret_key_ref: Some(SecretKeySelector {
                name: secret_name.to_string(),
                key: key.to_string(),
                optional: Some(optional),
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hiveplane_core::types::agent::{AgentRuntime, AgentSpec, AgentTemplateSpec};

    fn make_agent(name: &str, ns: &str) -> Agent {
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
        agent.metadata.namespace = Some(ns.to_string());
        agent.metadata.uid = Some("uid-1234".to_string());
        agent
    }

    #[test]
    fn job_lives_in_agent_namespace_and_owns_to_agent() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "ghcr.io/hiveplane/operator:1.0", "7d", "my-bucket");

        assert_eq!(job.metadata.namespace.as_deref(), Some("tenant-a"));
        assert!(
            job.metadata
                .name
                .as_deref()
                .unwrap()
                .starts_with("hiveplane-history-cleanup-my-agent-")
        );

        let refs = job.metadata.owner_references.as_ref().unwrap();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "my-agent");
        assert_eq!(refs[0].uid, "uid-1234");
        assert_eq!(refs[0].controller, Some(true));
        assert_eq!(refs[0].block_owner_deletion, Some(true));
    }

    #[test]
    fn pod_disables_token_automount_and_uses_per_agent_sa() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        let spec = job.spec.unwrap().template.spec.unwrap();

        assert_eq!(
            spec.service_account_name.as_deref(),
            Some("hiveplane-agent-my-agent")
        );
        assert_eq!(spec.automount_service_account_token, Some(false));
        assert_eq!(spec.restart_policy.as_deref(), Some("OnFailure"));
    }

    #[test]
    fn container_aws_creds_use_explicit_secret_key_ref() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        let c = &job.spec.unwrap().template.spec.unwrap().containers[0];

        let env = c.env.as_ref().unwrap();

        // Check that env_from is not set (we removed it)
        assert!(c.env_from.is_none());

        // AWS_ACCESS_KEY_ID must use secretKeyRef pointing to our secret
        let access_key_var = env.iter().find(|v| v.name == "AWS_ACCESS_KEY_ID").unwrap();
        let secret_ref = access_key_var
            .value_from
            .as_ref()
            .unwrap()
            .secret_key_ref
            .as_ref()
            .unwrap();
        assert_eq!(secret_ref.name, "s3-secret");
        assert_eq!(secret_ref.key, "access-key-id");
        assert_eq!(secret_ref.optional, Some(false));

        // AWS_SECRET_ACCESS_KEY must also be required (not optional)
        let secret_key_var = env
            .iter()
            .find(|v| v.name == "AWS_SECRET_ACCESS_KEY")
            .unwrap();
        let secret_ref2 = secret_key_var
            .value_from
            .as_ref()
            .unwrap()
            .secret_key_ref
            .as_ref()
            .unwrap();
        assert_eq!(secret_ref2.name, "s3-secret");
        assert_eq!(secret_ref2.key, "secret-access-key");
        assert_eq!(secret_ref2.optional, Some(false));
    }

    #[test]
    fn cleanup_ttl_and_bucket_are_in_env() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        let c = &job.spec.unwrap().template.spec.unwrap().containers[0];
        let env = c.env.as_ref().unwrap();

        let ttl_var = env
            .iter()
            .find(|v| v.name == "HIVEPLANE_CLEANUP_TTL")
            .expect("HIVEPLANE_CLEANUP_TTL must be in env");
        assert_eq!(ttl_var.value.as_deref(), Some("7d"));

        let bucket_var = env
            .iter()
            .find(|v| v.name == "HIVEPLANE_CLEANUP_BUCKET")
            .expect("HIVEPLANE_CLEANUP_BUCKET must be in env");
        assert_eq!(bucket_var.value.as_deref(), Some("my-bucket"));
    }

    #[test]
    fn container_args_invoke_cleanup_mode_with_agent_name() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        let c = &job.spec.unwrap().template.spec.unwrap().containers[0];
        let args = c.args.as_ref().unwrap();
        assert!(args.iter().any(|a| a == "--mode=history-cleanup"));
        assert!(args.iter().any(|a| a == "--agent=my-agent"));
    }

    #[test]
    fn backoff_limit_is_three() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        assert_eq!(job.spec.unwrap().backoff_limit, Some(3));
    }

    #[test]
    fn container_sets_namespace_via_downward_api() {
        let agent = make_agent("my-agent", "tenant-a");
        let job = build_job_manifest(&agent, "s3-secret", "img:1.0", "7d", "my-bucket");
        let c = &job.spec.unwrap().template.spec.unwrap().containers[0];
        let env = c.env.as_ref().unwrap();
        let ns_var = env
            .iter()
            .find(|v| v.name == "HIVEPLANE_AGENT_NAMESPACE")
            .unwrap();
        assert_eq!(
            ns_var
                .value_from
                .as_ref()
                .unwrap()
                .field_ref
                .as_ref()
                .unwrap()
                .field_path,
            "metadata.namespace"
        );
    }
}
