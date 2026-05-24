use super::history_store::build_history_store;
use crate::output::print_table;
use anyhow::Result;
use hiveplane_history::{HistoryEntry, HistoryRecord};
use kube::Client;

pub async fn run(client: &Client, namespace: &str, agent: &str) -> Result<()> {
    let store = build_history_store(client, namespace, agent).await?;
    let prefix = format!("{}/{}/", namespace, agent);
    let paths = store.list(&prefix).await?;

    if paths.is_empty() {
        println!("No resources found.");
        return Ok(());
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

    // Sort newest first
    records.sort_by_key(|r| std::cmp::Reverse(r.epoch_ms));

    let rows: Vec<Vec<String>> = records.iter().map(history_row).collect();

    print_table(
        &[
            "TASK", "ATTEMPT", "STATUS", "COST", "TOKENS", "DURATION", "AGE",
        ],
        &rows,
    );

    Ok(())
}

fn summary_metrics(record: &HistoryRecord) -> Option<(u64, f64, f64)> {
    record.entries.iter().find_map(|entry| {
        if let HistoryEntry::Summary {
            total_tokens,
            total_cost_usd,
            duration_secs,
            ..
        } = entry
        {
            Some((*total_tokens, *total_cost_usd, *duration_secs))
        } else {
            None
        }
    })
}

fn status_for_record(record: &HistoryRecord, has_summary: bool) -> &'static str {
    if record
        .entries
        .iter()
        .any(|entry| matches!(entry, HistoryEntry::Error { .. }))
    {
        "Error"
    } else if has_summary {
        "Completed"
    } else {
        "Partial"
    }
}

fn history_row(record: &HistoryRecord) -> Vec<String> {
    let summary = summary_metrics(record);
    let status = status_for_record(record, summary.is_some());

    let (cost, tokens, duration) =
        if let Some((total_tokens, total_cost_usd, duration_secs)) = summary {
            (
                format!("${:.4}", total_cost_usd),
                total_tokens.to_string(),
                format!("{duration_secs:.1}s"),
            )
        } else {
            ("-".to_string(), "-".to_string(), "-".to_string())
        };

    vec![
        record.task.clone(),
        record.attempt.to_string(),
        status.to_string(),
        cost,
        tokens,
        duration,
        format_epoch_age(record.epoch_ms),
    ]
}

/// Convert epoch milliseconds to a human-readable age string.
fn format_epoch_age(epoch_ms: u64) -> String {
    let now_ms = jiff::Timestamp::now().as_millisecond() as u64;
    let elapsed_ms = now_ms.saturating_sub(epoch_ms);
    let total_secs = elapsed_ms / 1000;

    let days = total_secs / 86400;
    let hours = total_secs / 3600;
    let minutes = total_secs / 60;

    if days > 0 {
        format!("{days}d")
    } else if hours > 0 {
        format!("{hours}h")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{total_secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn now_epoch_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    #[test]
    fn test_format_epoch_age_recent() {
        // An epoch within the last minute should return something like "Xs"
        let epoch_ms = now_epoch_ms() - 5_000; // 5 seconds ago
        let age = format_epoch_age(epoch_ms);
        assert!(
            age.ends_with('s'),
            "Expected seconds for recent epoch, got: {age}"
        );
    }

    #[test]
    fn test_format_epoch_age_one_hour() {
        let epoch_ms = now_epoch_ms() - 3_600_000; // 1 hour ago
        let age = format_epoch_age(epoch_ms);
        assert_eq!(age, "1h");
    }

    #[test]
    fn test_format_epoch_age_two_days() {
        let epoch_ms = now_epoch_ms() - 2 * 86_400_000; // 2 days ago
        let age = format_epoch_age(epoch_ms);
        assert_eq!(age, "2d");
    }

    #[test]
    fn test_format_epoch_age_five_minutes() {
        let epoch_ms = now_epoch_ms() - 5 * 60_000; // 5 minutes ago
        let age = format_epoch_age(epoch_ms);
        assert_eq!(age, "5m");
    }

    #[test]
    fn test_format_epoch_age_zero() {
        // epoch_ms == now should return "0s"
        let epoch_ms = now_epoch_ms();
        let age = format_epoch_age(epoch_ms);
        assert!(
            age.ends_with('s'),
            "Expected seconds for present epoch, got: {age}"
        );
    }

    fn make_record(entries: Vec<HistoryEntry>) -> HistoryRecord {
        let mut record = HistoryRecord::new("default", "agent-a", "task-a", 2);
        record.epoch_ms = now_epoch_ms().saturating_sub(5_000);
        record.entries = entries;
        record
    }

    #[test]
    fn test_status_for_record_error_takes_precedence_over_summary() {
        let record = make_record(vec![
            HistoryEntry::Summary {
                total_tokens: 10,
                total_cost_usd: 0.10,
                task_input: "prompt".to_string(),
                final_output: Some("done".to_string()),
                duration_secs: 1.0,
            },
            HistoryEntry::Error {
                reason: "boom".to_string(),
                timestamp_ms: 123,
            },
        ]);

        assert_eq!(status_for_record(&record, true), "Error");
    }

    #[test]
    fn test_history_row_renders_completed_summary_values() {
        let record = make_record(vec![HistoryEntry::Summary {
            total_tokens: 321,
            total_cost_usd: 1.2345,
            task_input: "prompt".to_string(),
            final_output: Some("done".to_string()),
            duration_secs: 9.5,
        }]);

        let row = history_row(&record);
        assert_eq!(row[0], "task-a");
        assert_eq!(row[1], "2");
        assert_eq!(row[2], "Completed");
        assert_eq!(row[3], "$1.2345");
        assert_eq!(row[4], "321");
        assert_eq!(row[5], "9.5s");
    }

    #[test]
    fn test_history_row_renders_partial_when_summary_missing() {
        let record = make_record(vec![HistoryEntry::Message {
            role: "user".to_string(),
            content: "hello".to_string(),
            model: None,
            timestamp_ms: 123,
        }]);

        let row = history_row(&record);
        assert_eq!(row[2], "Partial");
        assert_eq!(row[3], "-");
        assert_eq!(row[4], "-");
        assert_eq!(row[5], "-");
    }
}
