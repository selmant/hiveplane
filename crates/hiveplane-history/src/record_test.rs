use std::sync::Arc;

use super::*;
use crate::store::HistoryStore;

// ============ HistoryRecord Serialization Tests ============

#[test]
fn test_record_schema_version() {
    let record = HistoryRecord::new("ns1", "agent1", "task1", 0);
    assert_eq!(record.schema_version, "v1");
}

#[test]
fn test_record_serializes_camel_case() {
    let record = HistoryRecord::new("ns1", "agent1", "task1", 0);
    let json = serde_json::to_string(&record).expect("serialize");

    // Verify camelCase field names
    assert!(
        json.contains("\"schemaVersion\""),
        "expected camelCase schemaVersion in: {json}"
    );
    assert!(
        json.contains("\"epochMs\""),
        "expected camelCase epochMs in: {json}"
    );
    assert!(
        json.contains("\"budgetSnapshot\""),
        "expected camelCase budgetSnapshot in: {json}"
    );
    assert!(
        json.contains("\"v1\""),
        "expected schema_version value v1 in: {json}"
    );
}

#[test]
fn test_record_roundtrip_with_budget_snapshot() {
    let mut record = HistoryRecord::new("ns1", "agent1", "task1", 1);
    record.budget_snapshot = Some(BudgetSnapshot {
        tokens_used: 1500,
        cost_used_usd: 0.003,
        budget_action: Some("alert".to_string()),
    });

    let json = serde_json::to_string(&record).expect("serialize");
    let decoded: HistoryRecord = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(decoded.schema_version, "v1");
    assert_eq!(decoded.namespace, "ns1");
    assert_eq!(decoded.agent, "agent1");
    assert_eq!(decoded.task, "task1");
    assert_eq!(decoded.attempt, 1);

    let snapshot = decoded.budget_snapshot.expect("budget snapshot present");
    assert_eq!(snapshot.tokens_used, 1500);
    assert!((snapshot.cost_used_usd - 0.003).abs() < f64::EPSILON);
    assert_eq!(snapshot.budget_action, Some("alert".to_string()));
}

#[test]
fn test_record_roundtrip_without_budget_snapshot() {
    let record = HistoryRecord::new("ns2", "agent2", "task2", 0);

    let json = serde_json::to_string(&record).expect("serialize");
    let decoded: HistoryRecord = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(decoded.namespace, "ns2");
    assert!(decoded.budget_snapshot.is_none());
}

// ============ history_path Tests ============

#[test]
fn test_history_path_format() {
    let path = history_path("default", "myagent", "task-abc", 2, 1711234567000);
    assert_eq!(path, "default/myagent/task-abc/2-1711234567000.jsonl");
}

#[test]
fn test_history_path_zero_attempt() {
    let path = history_path("ns", "agent", "task", 0, 0);
    assert_eq!(path, "ns/agent/task/0-0.jsonl");
}

// ============ Trait Object Safety Test ============

#[test]
fn test_trait_object_safe() {
    // This test verifies that Arc<dyn HistoryStore> compiles.
    // It uses a dummy function that accepts the trait object.
    fn accepts_store(_store: Arc<dyn HistoryStore>) {}

    // If this compiles, the trait is object-safe.
    // We verify via a type assertion (no runtime needed).
    let _ = accepts_store as fn(Arc<dyn HistoryStore>);
}

// ============ BudgetSnapshot Serialization Tests ============

#[test]
fn test_budget_snapshot_camel_case() {
    let snapshot = BudgetSnapshot {
        tokens_used: 100,
        cost_used_usd: 0.0002,
        budget_action: Some("throttle".to_string()),
    };

    let json = serde_json::to_string(&snapshot).expect("serialize");
    assert!(
        json.contains("\"tokensUsed\""),
        "expected tokensUsed in: {json}"
    );
    assert!(
        json.contains("\"costUsedUsd\""),
        "expected costUsedUsd in: {json}"
    );
    assert!(
        json.contains("\"budgetAction\""),
        "expected budgetAction in: {json}"
    );
}

#[test]
fn test_budget_snapshot_none_action() {
    let snapshot = BudgetSnapshot {
        tokens_used: 50,
        cost_used_usd: 0.0001,
        budget_action: None,
    };

    let json = serde_json::to_string(&snapshot).expect("serialize");
    let decoded: BudgetSnapshot = serde_json::from_str(&json).expect("deserialize");
    assert!(decoded.budget_action.is_none());
}

// ============ HistoryEntry Serialization Tests ============

#[test]
fn test_history_entry_message_roundtrip() {
    let entry = HistoryEntry::Message {
        role: "user".to_string(),
        content: "Hello".to_string(),
        model: Some("claude-3".to_string()),
        timestamp_ms: 1711234567000,
    };

    let mut record = HistoryRecord::new("ns", "agent", "task", 0);
    record.entries.push(entry);

    let json = serde_json::to_string(&record).expect("serialize");
    let decoded: HistoryRecord = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(decoded.entries.len(), 1);
    match &decoded.entries[0] {
        HistoryEntry::Message {
            role,
            content,
            model,
            timestamp_ms,
        } => {
            assert_eq!(role, "user");
            assert_eq!(content, "Hello");
            assert_eq!(model, &Some("claude-3".to_string()));
            assert_eq!(*timestamp_ms, 1711234567000);
        }
        _ => panic!("Expected Message entry"),
    }
}
