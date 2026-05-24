use async_trait::async_trait;

use crate::error::HistoryError;
use crate::record::HistoryRecord;

#[async_trait]
pub trait HistoryStore: Send + Sync {
    /// Write a history record. Path is derived from record fields.
    async fn write(&self, record: &HistoryRecord) -> Result<(), HistoryError>;

    /// Read a history record by its storage path.
    async fn read(&self, path: &str) -> Result<HistoryRecord, HistoryError>;

    /// List all record paths for a given namespace/agent prefix.
    async fn list(&self, prefix: &str) -> Result<Vec<String>, HistoryError>;

    /// Delete a record by its storage path.
    async fn delete(&self, path: &str) -> Result<(), HistoryError>;
}
