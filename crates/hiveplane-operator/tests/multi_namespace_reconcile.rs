//! Integration: operator with WATCH_NAMESPACES=ns-a,ns-b reconciles agents
//! in those two namespaces and ignores agents in ns-c.

mod live_support;

use live_support::Harness;

#[tokio::test]
#[ignore = "requires running container engine (kind / docker); set HIVEPLANE_LIVE_TESTS=1"]
async fn reconciles_only_watched_namespaces() {
    let hx = Harness::new()
        .await
        .with_watch_namespaces(&["ns-a", "ns-b"])
        .install_operator()
        .await;

    hx.create_namespace("ns-a").await;
    hx.create_namespace("ns-b").await;
    hx.create_namespace("ns-c").await;

    hx.apply_agent("ns-a", "agent-a").await;
    hx.apply_agent("ns-b", "agent-b").await;
    hx.apply_agent("ns-c", "agent-c").await;

    hx.wait_for_agent_status("ns-a", "agent-a", "Running")
        .await
        .unwrap();
    hx.wait_for_agent_status("ns-b", "agent-b", "Running")
        .await
        .unwrap();

    // ns-c agent should NOT progress to Running: operator is not watching ns-c
    let progressed = hx
        .wait_for_agent_status_with_timeout(
            "ns-c",
            "agent-c",
            "Running",
            std::time::Duration::from_secs(20),
        )
        .await;
    assert!(
        progressed.is_err(),
        "agent-c in unwatched namespace must not be reconciled"
    );
}
