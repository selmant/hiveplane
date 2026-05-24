use anyhow::{Result, bail};
use hiveplane_core::AgentTask;
use hiveplane_history::{BudgetSnapshot, HistoryEntry, HistoryRecord};
use kube::{Api, Client};

use super::history_store::build_history_store;

pub async fn run(client: &Client, namespace: &str, task_id: &str) -> Result<()> {
    let task_api: Api<AgentTask> = Api::namespaced(client.clone(), namespace);
    let task = task_api.get(task_id).await?;

    let history_ref = task
        .status
        .as_ref()
        .and_then(|s| s.history_ref.as_ref())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Task '{}' has no history records (history_ref is not set)",
                task_id
            )
        })?;

    let agent_name = &task.spec.agent_ref;
    let store = build_history_store(client, namespace, agent_name).await?;

    let paths = store.list(history_ref).await?;

    if paths.is_empty() {
        bail!("No history records found for task '{}'", task_id);
    }

    let mut records: Vec<HistoryRecord> = Vec::new();
    for path in &paths {
        match store.read(path).await {
            Ok(record) => records.push(record),
            Err(e) => {
                tracing::warn!("Failed to read history record at {}: {}", path, e);
            }
        }
    }

    sort_records_chronological(&mut records);

    println!("=== History for task: {} ===\n", task_id);
    for record in &records {
        print_record(record);
    }

    Ok(())
}

fn sort_records_chronological(records: &mut [HistoryRecord]) {
    // Sort by (attempt, epoch_ms) ascending — chronological order
    records.sort_by(|a, b| a.attempt.cmp(&b.attempt).then(a.epoch_ms.cmp(&b.epoch_ms)));
}

fn print_record(record: &HistoryRecord) {
    println!(
        "--- Attempt {} (recorded {}) ---",
        record.attempt,
        format_timestamp_ms(record.epoch_ms)
    );

    if let Some(budget) = &record.budget_snapshot {
        print_budget_snapshot(budget);
    }

    for entry in &record.entries {
        print_entry(entry);
    }

    println!();
}

fn print_budget_snapshot(budget: &BudgetSnapshot) {
    let action_suffix = if let Some(action) = &budget.budget_action {
        format!(", action: {}", action)
    } else {
        String::new()
    };
    println!(
        "  Budget: {} tokens, ${:.4} spent{}",
        budget.tokens_used, budget.cost_used_usd, action_suffix
    );
}

fn print_entry(entry: &HistoryEntry) {
    match entry {
        HistoryEntry::Message {
            role,
            content,
            model,
            timestamp_ms,
        } => {
            println!(
                "[{}] [{}] {}",
                format_timestamp_ms(*timestamp_ms),
                role.to_uppercase(),
                truncate_display(content, 500)
            );
            if let Some(m) = model {
                println!("  model: {}", m);
            }
        }
        HistoryEntry::ToolCall {
            tool_name,
            arguments,
            result,
            timestamp_ms,
        } => {
            println!(
                "[{}] TOOL: {}",
                format_timestamp_ms(*timestamp_ms),
                tool_name
            );
            println!("  args: {}", truncate_display(arguments, 200));
            if let Some(r) = result {
                println!("  result: {}", truncate_display(r, 200));
            }
        }
        HistoryEntry::Summary {
            total_tokens,
            total_cost_usd,
            task_input,
            final_output,
            duration_secs,
        } => {
            let output_str = final_output
                .as_deref()
                .map(|s| truncate_display(s, 200))
                .unwrap_or_else(|| "<none>".to_string());
            println!("--- Summary ---");
            println!("  Tokens: {}", total_tokens);
            println!("  Cost:   ${:.4}", total_cost_usd);
            println!("  Duration: {:.1}s", duration_secs);
            println!("  Input:  {}", truncate_display(task_input, 200));
            println!("  Output: {}", output_str);
        }
        HistoryEntry::Error {
            reason,
            timestamp_ms,
        } => {
            println!("[{}] ERROR: {}", format_timestamp_ms(*timestamp_ms), reason);
        }
        HistoryEntry::SafetyEvent {
            kind,
            mode,
            direction,
            detections,
            timestamp_ms,
        } => {
            let det_str = detections
                .iter()
                .map(|(class, count)| format!("{class}×{count}"))
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "[{}] SAFETY [{}] {direction} {kind}: {det_str}",
                format_timestamp_ms(*timestamp_ms),
                mode,
            );
        }
    }
}

fn format_timestamp_ms(epoch_ms: u64) -> String {
    match jiff::Timestamp::from_millisecond(epoch_ms as i64) {
        Ok(ts) => ts.strftime("%Y-%m-%d %H:%M:%S").to_string(),
        Err(_) => epoch_ms.to_string(),
    }
}

fn truncate_display(s: &str, max_len: usize) -> String {
    // Replace newlines with literal \n for single-line display
    let single_line = s.replace('\n', "\\n");
    if single_line.len() <= max_len {
        single_line
    } else {
        format!("{}...", &single_line[..max_len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record(task: &str, attempt: u32, epoch_ms: u64) -> HistoryRecord {
        let mut record = HistoryRecord::new("default", "agent-a", task, attempt);
        record.epoch_ms = epoch_ms;
        record
    }

    #[test]
    fn test_format_timestamp_ms_valid() {
        // 2024-01-15 10:30:00 UTC in milliseconds
        // 2024-01-15 00:00:00 UTC = 1705276800 seconds = 1705276800000 ms
        // plus 10h 30m = 37800 secs = 37800000 ms
        let epoch_ms = 1705276800000 + 37800000;
        let result = format_timestamp_ms(epoch_ms);
        assert_eq!(result, "2024-01-15 10:30:00");
    }

    #[test]
    fn test_format_timestamp_ms_zero() {
        let result = format_timestamp_ms(0);
        assert_eq!(result, "1970-01-01 00:00:00");
    }

    #[test]
    fn test_truncate_display_short() {
        let s = "hello world";
        let result = truncate_display(s, 500);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_truncate_display_long() {
        let s = "a".repeat(300);
        let result = truncate_display(&s, 200);
        assert!(result.ends_with("..."));
        // The non-truncated part should be 200 chars + "..." = 203 total
        assert_eq!(result.len(), 203);
        assert_eq!(&result[..200], "a".repeat(200));
    }

    #[test]
    fn test_truncate_display_newlines() {
        let s = "line1\nline2\nline3";
        let result = truncate_display(s, 500);
        assert_eq!(result, "line1\\nline2\\nline3");
    }

    #[test]
    fn test_sort_records_chronological_orders_by_attempt_then_epoch() {
        let mut records = vec![
            make_record("task-a", 2, 3000),
            make_record("task-a", 1, 2000),
            make_record("task-a", 1, 1000),
            make_record("task-a", 2, 2500),
        ];

        sort_records_chronological(&mut records);
        let attempts_and_epochs: Vec<(u32, u64)> = records
            .iter()
            .map(|record| (record.attempt, record.epoch_ms))
            .collect();
        assert_eq!(
            attempts_and_epochs,
            vec![(1, 1000), (1, 2000), (2, 2500), (2, 3000)]
        );
    }
}
