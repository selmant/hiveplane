//! Integration: install only the tenant Role (no ClusterRole at all) and
//! confirm the operator can complete a full reconcile in that namespace.

mod live_support;

use live_support::Harness;

#[tokio::test]
#[ignore = "requires running container engine (kind / docker); set HIVEPLANE_LIVE_TESTS=1"]
async fn tenant_role_alone_is_sufficient() {
    let hx = Harness::new()
        .await
        .with_watch_namespaces(&["only-ns"])
        .without_cluster_roles(true)
        .install_operator()
        .await;

    hx.create_namespace("only-ns").await;
    hx.apply_agent("only-ns", "the-agent").await;

    hx.wait_for_agent_status("only-ns", "the-agent", "Running")
        .await
        .unwrap();

    // Per-agent SA/Role/RoleBinding must exist
    assert!(
        hx.exists_service_account("only-ns", "hiveplane-agent-the-agent")
            .await
    );
    assert!(hx.exists_role("only-ns", "hiveplane-agent-the-agent").await);
    assert!(
        hx.exists_role_binding("only-ns", "hiveplane-agent-the-agent")
            .await
    );
}
