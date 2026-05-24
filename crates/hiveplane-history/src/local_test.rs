use std::sync::Arc;

use super::*;
use crate::error::HistoryError;
use crate::record::{BudgetSnapshot, HistoryRecord, history_path};
use crate::store::HistoryStore;
use tempfile::TempDir;

fn make_store(dir: &TempDir) -> LocalHistoryStore {
    LocalHistoryStore::new(dir.path().to_path_buf()).expect("create store")
}

fn make_record(namespace: &str, agent: &str, task: &str, attempt: u32) -> HistoryRecord {
    let mut record = HistoryRecord::new(namespace, agent, task, attempt);
    record.epoch_ms = 1711234567000; // Fixed for predictable paths
    record
}

// ============ Write / Read Round-Trip Tests ============

#[tokio::test]
async fn test_local_write_read_roundtrip() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    let mut record = make_record("default", "myagent", "task-1", 0);
    record.budget_snapshot = Some(BudgetSnapshot {
        tokens_used: 500,
        cost_used_usd: 0.001,
        budget_action: None,
    });

    store.write(&record).await.expect("write");

    let path = history_path("default", "myagent", "task-1", 0, 1711234567000);
    let read_back = store.read(&path).await.expect("read");

    assert_eq!(read_back.schema_version, "v1");
    assert_eq!(read_back.namespace, "default");
    assert_eq!(read_back.agent, "myagent");
    assert_eq!(read_back.task, "task-1");
    assert_eq!(read_back.attempt, 0);
    assert_eq!(read_back.epoch_ms, 1711234567000);

    let snapshot = read_back.budget_snapshot.expect("budget snapshot");
    assert_eq!(snapshot.tokens_used, 500);
}

// ============ List Tests ============

#[tokio::test]
async fn test_local_list_returns_both_records() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    let mut record1 = make_record("ns", "agent", "task-a", 0);
    record1.epoch_ms = 1000;

    let mut record2 = make_record("ns", "agent", "task-b", 1);
    record2.epoch_ms = 2000;

    store.write(&record1).await.expect("write record1");
    store.write(&record2).await.expect("write record2");

    let paths = store.list("ns/agent").await.expect("list");

    assert_eq!(paths.len(), 2, "expected 2 paths, got: {paths:?}");

    let path1 = history_path("ns", "agent", "task-a", 0, 1000);
    let path2 = history_path("ns", "agent", "task-b", 1, 2000);

    assert!(
        paths.iter().any(|p| p.ends_with(&path1)),
        "path1 not found in: {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.ends_with(&path2)),
        "path2 not found in: {paths:?}"
    );
}

#[tokio::test]
async fn test_local_list_task_prefix_filters_records() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    let mut record_a = make_record("ns", "agent", "task-a", 0);
    record_a.epoch_ms = 1000;
    let mut record_b = make_record("ns", "agent", "task-b", 0);
    record_b.epoch_ms = 2000;

    store.write(&record_a).await.expect("write record_a");
    store.write(&record_b).await.expect("write record_b");

    let filtered = store.list("ns/agent/task-a").await.expect("list task-a");
    assert_eq!(filtered.len(), 1, "expected a single task-a record");

    let task_a_path = history_path("ns", "agent", "task-a", 0, 1000);
    assert!(
        filtered.iter().any(|path| path.ends_with(&task_a_path)),
        "expected task-a path in filtered listing, got: {filtered:?}"
    );
}

// ============ Delete Tests ============

#[tokio::test]
async fn test_local_delete_returns_not_found_on_read() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    let record = make_record("ns", "agent", "task-del", 0);
    store.write(&record).await.expect("write");

    let path = history_path("ns", "agent", "task-del", 0, 1711234567000);
    store.delete(&path).await.expect("delete");

    let result = store.read(&path).await;
    assert!(matches!(result, Err(HistoryError::NotFound(_))));
}

// ============ Not Found Tests ============

#[tokio::test]
async fn test_local_read_nonexistent_returns_not_found() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    let result = store.read("nonexistent/path/record.jsonl").await;
    assert!(matches!(result, Err(HistoryError::NotFound(_))));
}

// ============ Empty Prefix Tests ============

#[tokio::test]
async fn test_local_list_empty_prefix_returns_nothing() {
    let dir = TempDir::new().expect("tempdir");
    let store = make_store(&dir);

    // List a prefix that has no records
    let paths = store.list("empty-ns/no-agent").await.expect("list");
    assert!(paths.is_empty(), "expected empty list, got: {paths:?}");
}

// ============ Arc<dyn HistoryStore> Usage Test ============

#[tokio::test]
async fn test_local_store_as_arc_dyn() {
    let dir = TempDir::new().expect("tempdir");
    let store: Arc<dyn HistoryStore> =
        Arc::new(LocalHistoryStore::new(dir.path().to_path_buf()).expect("create store"));

    let record = make_record("ns", "agent", "task-arc", 0);
    store.write(&record).await.expect("write via trait object");

    let path = history_path("ns", "agent", "task-arc", 0, 1711234567000);
    let read_back = store.read(&path).await.expect("read via trait object");
    assert_eq!(read_back.task, "task-arc");
}
