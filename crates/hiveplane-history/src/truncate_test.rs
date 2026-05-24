use super::{DEFAULT_MAX_CONTEXT_TOKENS, count_tokens_approx, truncate_messages};
use crate::record::HistoryEntry;

// ============================================================
// count_tokens_approx
// ============================================================

#[test]
fn test_count_tokens_approx_hello_world() {
    // "hello world" is 11 bytes, 11 / 4 = 2
    assert_eq!(count_tokens_approx("hello world"), 2);
}

#[test]
fn test_count_tokens_approx_empty() {
    assert_eq!(count_tokens_approx(""), 0);
}

#[test]
fn test_count_tokens_approx_single_char() {
    // 1 byte: 1 / 4 = 0
    assert_eq!(count_tokens_approx("a"), 0);
}

#[test]
fn test_count_tokens_approx_four_chars() {
    // 4 bytes: 4 / 4 = 1
    assert_eq!(count_tokens_approx("abcd"), 1);
}

#[test]
fn test_count_tokens_approx_large() {
    // 100 bytes / 4 = 25
    let s = "a".repeat(100);
    assert_eq!(count_tokens_approx(&s), 25);
}

// ============================================================
// DEFAULT_MAX_CONTEXT_TOKENS
// ============================================================

#[test]
fn test_default_max_context_tokens_is_4096() {
    assert_eq!(DEFAULT_MAX_CONTEXT_TOKENS, 4096);
}

// ============================================================
// truncate_messages - basic behavior
// ============================================================

#[test]
fn test_truncate_empty_entries_returns_empty() {
    let result = truncate_messages(&[], 4096);
    assert!(result.is_empty());
}

#[test]
fn test_truncate_three_messages_under_budget_returns_all() {
    // 3 messages with small content, well under 4096 tokens
    let entries = vec![
        make_message("user", "hello"),      // 5 bytes = 1 token
        make_message("assistant", "world"), // 5 bytes = 1 token
        make_message("user", "ok"),         // 2 bytes = 0 tokens
    ];
    let result = truncate_messages(&entries, 4096);
    assert_eq!(result.len(), 3);
}

#[test]
fn test_truncate_10_messages_totaling_5000_tokens_returns_subset() {
    // Each message body = 500 * 4 = 2000 bytes => 500 tokens
    // 10 messages => 5000 total tokens
    // budget = 4096 * 0.8 = 3276 tokens
    // So only 6 messages fit (6 * 500 = 3000 <= 3276, 7 * 500 = 3500 > 3276)
    let body = "a".repeat(2000); // 2000 bytes / 4 = 500 tokens
    let entries: Vec<HistoryEntry> = (0..10)
        .map(|i| {
            if i % 2 == 0 {
                make_message("user", &body)
            } else {
                make_message("assistant", &body)
            }
        })
        .collect();

    let result = truncate_messages(&entries, 4096);
    // Should keep at most floor(3276 / 500) = 6 messages
    assert!(
        result.len() <= 6,
        "got {} messages, expected <= 6",
        result.len()
    );
    assert!(!result.is_empty(), "should have at least some messages");
}

#[test]
fn test_truncate_200k_token_history_returns_under_budget() {
    // Each message = 400 bytes = 100 tokens
    // 2000 messages = 200k tokens total
    // budget = 4096 * 0.8 = 3276 tokens
    // at 100 tokens each, can fit floor(3276/100) = 32 messages
    let body = "a".repeat(400); // 400 bytes / 4 = 100 tokens
    let entries: Vec<HistoryEntry> = (0..2000)
        .map(|i| {
            if i % 2 == 0 {
                make_message("user", &body)
            } else {
                make_message("assistant", &body)
            }
        })
        .collect();

    let result = truncate_messages(&entries, 4096);
    let total_tokens: u32 = result
        .iter()
        .map(|e| {
            if let HistoryEntry::Message { content, .. } = e {
                count_tokens_approx(content)
            } else {
                0
            }
        })
        .sum();

    let budget = (4096_f64 * 0.8) as u32;
    assert!(
        total_tokens <= budget,
        "total_tokens {} exceeds budget {}",
        total_tokens,
        budget
    );
    assert!(!result.is_empty(), "result should not be empty");
}

#[test]
fn test_truncate_preserves_chronological_order() {
    // Create messages with identifiable content
    let entries = vec![
        make_message("user", "first message"),
        make_message("assistant", "second message"),
        make_message("user", "third message"),
    ];

    let result = truncate_messages(&entries, 4096);
    assert_eq!(result.len(), 3);

    // Verify order is preserved
    if let HistoryEntry::Message { content, .. } = &result[0] {
        assert_eq!(content, "first message");
    } else {
        panic!("expected Message");
    }
    if let HistoryEntry::Message { content, .. } = &result[1] {
        assert_eq!(content, "second message");
    } else {
        panic!("expected Message");
    }
    if let HistoryEntry::Message { content, .. } = &result[2] {
        assert_eq!(content, "third message");
    } else {
        panic!("expected Message");
    }
}

#[test]
fn test_truncate_when_truncated_oldest_are_dropped() {
    // With truncation, newest messages should be kept
    let body = "a".repeat(1200); // 300 tokens each
    // budget = 4096 * 0.8 = 3276 tokens
    // 10 * 300 = 3000 tokens total — should fit 10 messages
    // But let's use 15 * 300 = 4500 > 3276 — should drop some
    // floor(3276 / 300) = 10 messages retained

    let entries: Vec<HistoryEntry> = (0..15)
        .map(|i| {
            make_message(
                if i % 2 == 0 { "user" } else { "assistant" },
                &format!("{}{}", body, i),
            )
        })
        .collect();

    let result = truncate_messages(&entries, 4096);
    // Should keep the last 10 messages (newest), in order
    // The last entry in result should be the original entries[14]
    assert!(!result.is_empty());
    // result should end with entry 14's content
    if let HistoryEntry::Message { content, .. } = result.last().unwrap() {
        assert!(
            content.ends_with("14"),
            "last message should be the most recent"
        );
    } else {
        panic!("expected Message");
    }
}

#[test]
fn test_truncate_filters_non_message_entries() {
    let entries = vec![
        make_message("user", "hello"),
        HistoryEntry::ToolCall {
            tool_name: "bash".to_string(),
            arguments: "{}".to_string(),
            result: Some("ok".to_string()),
            timestamp_ms: 1000,
        },
        HistoryEntry::Summary {
            total_tokens: 100,
            total_cost_usd: 0.01,
            task_input: "input".to_string(),
            final_output: None,
            duration_secs: 1.0,
        },
        HistoryEntry::Error {
            reason: "oops".to_string(),
            timestamp_ms: 2000,
        },
        make_message("assistant", "world"),
    ];

    let result = truncate_messages(&entries, 4096);
    // Only Message entries are returned
    assert_eq!(result.len(), 2);
    for entry in &result {
        assert!(matches!(entry, HistoryEntry::Message { .. }));
    }
}

#[test]
fn test_truncate_filters_non_user_assistant_roles() {
    let entries = vec![
        make_message("user", "user msg"),
        make_message("assistant", "assistant msg"),
        make_message("tool", "tool msg"),
        make_message("system", "system msg"),
    ];

    let result = truncate_messages(&entries, 4096);
    // Only user and assistant roles
    assert_eq!(result.len(), 2);
    for entry in &result {
        if let HistoryEntry::Message { role, .. } = entry {
            assert!(
                role == "user" || role == "assistant",
                "unexpected role: {}",
                role
            );
        }
    }
}

// ============================================================
// Helpers
// ============================================================

fn make_message(role: &str, content: &str) -> HistoryEntry {
    HistoryEntry::Message {
        role: role.to_string(),
        content: content.to_string(),
        model: None,
        timestamp_ms: 0,
    }
}
