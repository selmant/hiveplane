use super::*;

#[test]
fn test_recovery_message_serde_roundtrip() {
    let msg = RecoveryMessage {
        role: "user".to_string(),
        content: "hello world".to_string(),
    };
    let json = serde_json::to_string(&msg).unwrap();
    let parsed: RecoveryMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.role, "user");
    assert_eq!(parsed.content, "hello world");
}

#[test]
fn test_apply_fresh_start_prepends_system_message() {
    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "hello"}]
    });
    let body_bytes = serde_json::to_vec(&body).unwrap();

    let ctx = RecoveryContext {
        mode: RecoveryMode::FreshStart,
        messages: vec![
            RecoveryMessage {
                role: "user".to_string(),
                content: "prior question".to_string(),
            },
            RecoveryMessage {
                role: "assistant".to_string(),
                content: "prior answer".to_string(),
            },
        ],
    };

    let result = apply_recovery_to_request(&body_bytes, &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&result).unwrap();
    let messages = parsed["messages"].as_array().unwrap();

    assert_eq!(messages.len(), 2); // system + original user
    assert_eq!(messages[0]["role"], "system");
    let content = messages[0]["content"].as_str().unwrap();
    assert!(content.contains("Continuing from previous session"));
    assert!(content.contains("user: prior question"));
    assert!(content.contains("assistant: prior answer"));
    assert_eq!(messages[1]["role"], "user");
    assert_eq!(messages[1]["content"], "hello");
}

#[test]
fn test_apply_resume_prepends_historical_messages() {
    let body = serde_json::json!({
        "model": "gpt-4",
        "messages": [{"role": "user", "content": "continue"}]
    });
    let body_bytes = serde_json::to_vec(&body).unwrap();

    let ctx = RecoveryContext {
        mode: RecoveryMode::Resume,
        messages: vec![
            RecoveryMessage {
                role: "user".to_string(),
                content: "first".to_string(),
            },
            RecoveryMessage {
                role: "assistant".to_string(),
                content: "second".to_string(),
            },
        ],
    };

    let result = apply_recovery_to_request(&body_bytes, &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&result).unwrap();
    let messages = parsed["messages"].as_array().unwrap();

    assert_eq!(messages.len(), 3); // 2 recovery + 1 original
    assert_eq!(messages[0]["role"], "user");
    assert_eq!(messages[0]["content"], "first");
    assert_eq!(messages[1]["role"], "assistant");
    assert_eq!(messages[1]["content"], "second");
    assert_eq!(messages[2]["role"], "user");
    assert_eq!(messages[2]["content"], "continue");
}

#[test]
fn test_apply_empty_messages_returns_unchanged() {
    let body = b"{\"model\":\"gpt-4\",\"messages\":[]}";
    let ctx = RecoveryContext {
        mode: RecoveryMode::FreshStart,
        messages: vec![],
    };

    let result = apply_recovery_to_request(body, &ctx);
    assert_eq!(result, body.to_vec());
}

#[test]
fn test_apply_non_json_returns_unchanged() {
    let body = b"not json at all";
    let ctx = RecoveryContext {
        mode: RecoveryMode::Resume,
        messages: vec![RecoveryMessage {
            role: "user".to_string(),
            content: "msg".to_string(),
        }],
    };

    let result = apply_recovery_to_request(body, &ctx);
    assert_eq!(result, body.to_vec());
}

#[test]
fn test_apply_preserves_model_and_other_fields() {
    let body = serde_json::json!({
        "model": "claude-3-opus",
        "max_tokens": 1024,
        "temperature": 0.7,
        "messages": [{"role": "user", "content": "test"}]
    });
    let body_bytes = serde_json::to_vec(&body).unwrap();

    let ctx = RecoveryContext {
        mode: RecoveryMode::FreshStart,
        messages: vec![RecoveryMessage {
            role: "user".to_string(),
            content: "prior".to_string(),
        }],
    };

    let result = apply_recovery_to_request(&body_bytes, &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&result).unwrap();
    assert_eq!(parsed["model"], "claude-3-opus");
    assert_eq!(parsed["max_tokens"], 1024);
    assert_eq!(parsed["temperature"], 0.7);
}
