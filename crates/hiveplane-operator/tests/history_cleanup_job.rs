//! Integration: when an Agent's TTL elapses, the operator creates a Job
//! (not a direct S3 call) with explicit secretKeyRef env vars referencing
//! the user Secret.

mod live_support;

use live_support::Harness;

#[tokio::test]
#[ignore = "requires running container engine (kind / docker); set HIVEPLANE_LIVE_TESTS=1"]
async fn ttl_elapsed_creates_cleanup_job() {
    let hx = Harness::new()
        .await
        .with_watch_namespaces(&["jobs-ns"])
        .install_operator()
        .await;

    hx.create_namespace("jobs-ns").await;
    hx.apply_dummy_s3_secret("jobs-ns", "s3-creds").await;

    // Apply an agent with a very short TTL and the S3-backed history backend.
    hx.apply_agent_with_history("jobs-ns", "ttl-agent", "1s", "s3-creds")
        .await;

    // Wait for the cleanup tick.
    hx.tick_cleanup_once().await;

    let jobs = hx
        .list_jobs("jobs-ns")
        .await
        .into_iter()
        .filter(|j| {
            j.metadata
                .name
                .as_deref()
                .map(|n| n.starts_with("hiveplane-history-cleanup-ttl-agent-"))
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();
    assert_eq!(jobs.len(), 1, "expected exactly one cleanup Job");

    let pod_spec = jobs[0]
        .spec
        .as_ref()
        .unwrap()
        .template
        .spec
        .as_ref()
        .unwrap();

    // Job must NOT use env_from (hyphenated keys are invalid for envFrom).
    assert!(
        pod_spec.containers[0].env_from.is_none(),
        "Job must NOT use envFrom — hyphenated Secret keys are invalid"
    );

    // Job must use explicit secretKeyRef env entries for AWS creds.
    let env = pod_spec.containers[0].env.as_ref().unwrap();
    let access_key_var = env
        .iter()
        .find(|v| v.name == "AWS_ACCESS_KEY_ID")
        .expect("AWS_ACCESS_KEY_ID must be in container env");
    let key_ref = access_key_var
        .value_from
        .as_ref()
        .and_then(|vf| vf.secret_key_ref.as_ref())
        .expect("AWS_ACCESS_KEY_ID must use secretKeyRef");
    assert_eq!(key_ref.name, "s3-creds");
    assert_eq!(key_ref.key, "access-key-id");

    // automountServiceAccountToken must be false (no K8s API access in pod).
    assert_eq!(
        pod_spec.automount_service_account_token,
        Some(false),
        "cleanup Job pod must not automount SA token"
    );
}
