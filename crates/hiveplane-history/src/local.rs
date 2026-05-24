use async_trait::async_trait;
use bytes::Bytes;
use futures::StreamExt;
use object_store::local::LocalFileSystem;
use object_store::path::Path as StorePath;
use object_store::{ObjectStore, ObjectStoreExt, PutPayload};
use std::path::PathBuf;

use crate::error::HistoryError;
use crate::record::{HistoryRecord, history_path};
use crate::store::HistoryStore;

pub struct LocalHistoryStore {
    inner: LocalFileSystem,
}

impl LocalHistoryStore {
    pub fn new(root: PathBuf) -> Result<Self, HistoryError> {
        std::fs::create_dir_all(&root).map_err(|e| HistoryError::Init(e.to_string()))?;
        let inner = LocalFileSystem::new_with_prefix(root)
            .map_err(|e| HistoryError::Init(e.to_string()))?;
        Ok(Self { inner })
    }
}

#[async_trait]
impl HistoryStore for LocalHistoryStore {
    async fn write(&self, record: &HistoryRecord) -> Result<(), HistoryError> {
        let path_str = history_path(
            &record.namespace,
            &record.agent,
            &record.task,
            record.attempt,
            record.epoch_ms,
        );

        let data =
            serde_json::to_vec(record).map_err(|e| HistoryError::Serialization(e.to_string()))?;

        let store_path = StorePath::from(path_str.as_str());
        let payload = PutPayload::from(Bytes::from(data));

        self.inner
            .put(&store_path, payload)
            .await
            .map_err(|e| HistoryError::Write(e.to_string()))?;

        Ok(())
    }

    async fn read(&self, path: &str) -> Result<HistoryRecord, HistoryError> {
        let store_path = StorePath::from(path);

        let result = self.inner.get(&store_path).await.map_err(|e| {
            if matches!(e, object_store::Error::NotFound { .. }) {
                HistoryError::NotFound(path.to_string())
            } else {
                HistoryError::Read(e.to_string())
            }
        })?;

        let data = result
            .bytes()
            .await
            .map_err(|e| HistoryError::Read(e.to_string()))?;

        let record = serde_json::from_slice::<HistoryRecord>(&data)
            .map_err(|e| HistoryError::Serialization(e.to_string()))?;

        Ok(record)
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, HistoryError> {
        let prefix_path = StorePath::from(prefix);

        let mut stream = self.inner.list(Some(&prefix_path));
        let mut paths = Vec::new();

        while let Some(meta) = stream.next().await {
            let meta = meta.map_err(|e| HistoryError::Read(e.to_string()))?;
            paths.push(meta.location.to_string());
        }

        Ok(paths)
    }

    async fn delete(&self, path: &str) -> Result<(), HistoryError> {
        let store_path = StorePath::from(path);

        self.inner.delete(&store_path).await.map_err(|e| {
            if matches!(e, object_store::Error::NotFound { .. }) {
                HistoryError::NotFound(path.to_string())
            } else {
                HistoryError::Delete(e.to_string())
            }
        })?;

        Ok(())
    }
}

#[cfg(test)]
#[path = "local_test.rs"]
mod tests;
