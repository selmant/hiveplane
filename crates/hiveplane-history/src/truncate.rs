use crate::record::HistoryEntry;

/// Default maximum context tokens (4096) for LLM context window budget.
pub const DEFAULT_MAX_CONTEXT_TOKENS: u32 = 4096;

/// Approximate token count for a string using the char/4 heuristic.
/// Returns `(s.len() / 4) as u32`.
pub fn count_tokens_approx(s: &str) -> u32 {
    (s.len() / 4) as u32
}

/// Truncate a list of history entries to fit within `max_tokens` with an 80% safety margin.
///
/// Steps:
/// 1. Filter to only `HistoryEntry::Message` with role "user" or "assistant".
/// 2. Walk from newest to oldest, accumulating token counts.
/// 3. Stop when the next message would exceed the 80% budget.
/// 4. Reverse the collected slice to restore chronological order.
pub fn truncate_messages(entries: &[HistoryEntry], max_tokens: u32) -> Vec<HistoryEntry> {
    let budget = (max_tokens as f64 * 0.8) as u32;

    // Filter to only user/assistant messages
    let messages: Vec<&HistoryEntry> = entries
        .iter()
        .filter(|e| matches!(e, HistoryEntry::Message { role, .. } if role == "user" || role == "assistant"))
        .collect();

    let mut selected: Vec<HistoryEntry> = Vec::new();
    let mut total_tokens: u32 = 0;

    // Walk newest to oldest
    for entry in messages.iter().rev() {
        if let HistoryEntry::Message { content, .. } = entry {
            let tokens = count_tokens_approx(content);
            if total_tokens + tokens > budget {
                break;
            }
            total_tokens += tokens;
            selected.push((*entry).clone());
        }
    }

    // Reverse to restore chronological order (oldest first)
    selected.reverse();
    selected
}

#[cfg(test)]
#[path = "truncate_test.rs"]
mod tests;
