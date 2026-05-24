use std::time::Duration;

use hiveplane_core::types::agent::HistoryConfig;
use hiveplane_history::{HistoryEntry, HistoryRecord};
use kube::Client;
use time::OffsetDateTime;
use tracing::warn;

use crate::ttl_cleanup::{
    build_store_from_config, build_store_from_config_for_namespace, parse_history_path,
};

#[derive(Debug, Clone, PartialEq)]
pub struct TerminalHistorySummary {
    pub last_run_cost: f64,
    pub last_run_duration_secs: f64,
    pub run_count: u32,
    pub attempt: u32,
    pub budget_tokens_used: Option<i64>,
    pub budget_cost_used_usd: Option<f64>,
    pub budget_action: Option<String>,
    pub enforcement_reason: Option<String>,
    pub summary_timestamp: OffsetDateTime,
}

pub async fn load_terminal_history_summary(
    history_ref: Option<&str>,
    history_config: Option<&HistoryConfig>,
) -> Option<TerminalHistorySummary> {
    let history_ref = history_ref?;
    let history_config = history_config?;

    match read_latest_history_record(history_ref, history_config).await {
        Ok(Some((record, run_count))) => {
            if let Some(summary) = extract_terminal_history_summary(&record, run_count) {
                Some(summary)
            } else {
                warn!(
                    history_ref = %history_ref,
                    "stored history record missing Summary entry for terminal history extraction"
                );
                None
            }
        }
        Ok(None) => {
            warn!(
                history_ref = %history_ref,
                "no stored history record available for terminal history extraction"
            );
            None
        }
        Err(error) => {
            warn!(
                history_ref = %history_ref,
                error = %error,
                "failed to derive terminal history summary from history store"
            );
            None
        }
    }
}

pub async fn load_terminal_history_summary_for_namespace(
    client: &Client,
    namespace: &str,
    history_ref: Option<&str>,
    history_config: Option<&HistoryConfig>,
) -> Option<TerminalHistorySummary> {
    let history_ref = history_ref?;
    let history_config = history_config?;

    match read_latest_history_record_for_namespace(client, namespace, history_ref, history_config)
        .await
    {
        Ok(Some((record, run_count))) => {
            if let Some(summary) = extract_terminal_history_summary(&record, run_count) {
                Some(summary)
            } else {
                warn!(
                    history_ref = %history_ref,
                    "stored history record missing Summary entry for terminal history extraction"
                );
                None
            }
        }
        Ok(None) => {
            warn!(
                history_ref = %history_ref,
                "no stored history record available for terminal history extraction"
            );
            None
        }
        Err(error) => {
            warn!(
                history_ref = %history_ref,
                error = %error,
                "failed to derive terminal history summary from history store"
            );
            None
        }
    }
}

pub fn extract_terminal_history_summary(
    record: &HistoryRecord,
    run_count: u32,
) -> Option<TerminalHistorySummary> {
    record.entries.iter().rev().find_map(|entry| match entry {
        HistoryEntry::Summary {
            total_cost_usd,
            duration_secs,
            ..
        } => Some(TerminalHistorySummary {
            last_run_cost: *total_cost_usd,
            last_run_duration_secs: *duration_secs,
            run_count,
            attempt: record.attempt,
            budget_tokens_used: record
                .budget_snapshot
                .as_ref()
                .and_then(|snapshot| i64::try_from(snapshot.tokens_used).ok()),
            budget_cost_used_usd: record
                .budget_snapshot
                .as_ref()
                .map(|snapshot| snapshot.cost_used_usd),
            budget_action: record
                .budget_snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.budget_action.clone()),
            enforcement_reason: detect_enforcement_reason(record),
            summary_timestamp: epoch_millis_to_utc(record.epoch_ms),
        }),
        _ => None,
    })
}

pub fn detect_enforcement_reason(record: &HistoryRecord) -> Option<String> {
    if let Some(action) = record
        .budget_snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.budget_action.as_ref())
        .filter(|action| !action.trim().is_empty())
    {
        return Some(format!("budget action `{}`", action.trim()));
    }

    record.entries.iter().rev().find_map(|entry| match entry {
        HistoryEntry::Error { reason, .. } if looks_like_enforcement_reason(reason) => {
            Some(reason.trim().to_string())
        }
        _ => None,
    })
}

async fn read_latest_history_record(
    history_ref: &str,
    history_config: &HistoryConfig,
) -> anyhow::Result<Option<(HistoryRecord, u32)>> {
    let store = tokio::time::timeout(
        Duration::from_secs(5),
        build_store_from_config(history_config),
    )
    .await
    .map_err(|_| anyhow::anyhow!("timeout building history store"))??;

    read_latest_history_record_from_store(history_ref, store).await
}

async fn read_latest_history_record_for_namespace(
    client: &Client,
    namespace: &str,
    history_ref: &str,
    history_config: &HistoryConfig,
) -> anyhow::Result<Option<(HistoryRecord, u32)>> {
    let store = tokio::time::timeout(
        Duration::from_secs(5),
        build_store_from_config_for_namespace(client, namespace, history_config),
    )
    .await
    .map_err(|_| anyhow::anyhow!("timeout building history store"))??;

    read_latest_history_record_from_store(history_ref, store).await
}

async fn read_latest_history_record_from_store(
    history_ref: &str,
    store: Box<dyn hiveplane_history::HistoryStore>,
) -> anyhow::Result<Option<(HistoryRecord, u32)>> {
    let paths = tokio::time::timeout(Duration::from_secs(5), store.list(history_ref))
        .await
        .map_err(|_| anyhow::anyhow!("timeout listing history paths"))??;
    if paths.is_empty() {
        return Ok(None);
    }

    let parsed_paths: Vec<_> = paths
        .iter()
        .filter_map(|path| parse_history_path(path).map(|(_, _, _, _, epoch_ms)| (epoch_ms, path)))
        .collect();
    let run_count = parsed_paths.len() as u32;
    let latest_path = match parsed_paths.iter().max_by_key(|(epoch_ms, _)| *epoch_ms) {
        Some((_, path)) => path.to_string(),
        None => return Ok(None),
    };

    let record = tokio::time::timeout(Duration::from_secs(5), store.read(&latest_path))
        .await
        .map_err(|_| anyhow::anyhow!("timeout reading history record"))??;

    Ok(Some((record, run_count)))
}

fn looks_like_enforcement_reason(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains("budget")
        || lower.contains("quota")
        || lower.contains("denied")
        || lower.contains("rejected")
        || lower.contains("allowed model")
}

fn epoch_millis_to_utc(epoch_ms: u64) -> OffsetDateTime {
    let nanos = (epoch_ms as i128) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extraction_uses_summary_entry_and_budget_snapshot() {
        let mut record = HistoryRecord::new("default", "agent-a", "task-a", 3);
        record.epoch_ms = 12_345;
        record.budget_snapshot = Some(hiveplane_history::BudgetSnapshot {
            tokens_used: 42,
            cost_used_usd: 0.7,
            budget_action: Some("pause".to_string()),
        });
        record.entries.push(HistoryEntry::Summary {
            total_tokens: 100,
            total_cost_usd: 0.25,
            task_input: "hello".to_string(),
            final_output: Some("done".to_string()),
            duration_secs: 9.5,
        });

        let summary = extract_terminal_history_summary(&record, 5).expect("summary should exist");
        assert_eq!(summary.last_run_cost, 0.25);
        assert_eq!(summary.last_run_duration_secs, 9.5);
        assert_eq!(summary.run_count, 5);
        assert_eq!(summary.attempt, 3);
        assert_eq!(summary.budget_tokens_used, Some(42));
        assert_eq!(summary.budget_action.as_deref(), Some("pause"));
        assert!(summary.enforcement_reason.is_some());
    }

    #[test]
    fn enforcement_reason_detects_budget_action() {
        let mut record = HistoryRecord::new("default", "agent-a", "task-a", 1);
        record.budget_snapshot = Some(hiveplane_history::BudgetSnapshot {
            tokens_used: 1,
            cost_used_usd: 0.01,
            budget_action: Some("pause".to_string()),
        });

        let reason = detect_enforcement_reason(&record).expect("reason should exist");
        assert!(reason.contains("budget action"));
    }

    #[test]
    fn enforcement_reason_detects_error_keywords() {
        let mut record = HistoryRecord::new("default", "agent-a", "task-a", 1);
        record.entries.push(HistoryEntry::Error {
            reason: "Request denied by budget policy".to_string(),
            timestamp_ms: 1,
        });

        let reason = detect_enforcement_reason(&record).expect("reason should exist");
        assert!(reason.contains("denied"));
    }
}
