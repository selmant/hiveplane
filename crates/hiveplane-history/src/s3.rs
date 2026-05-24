use async_trait::async_trait;
use bytes::Bytes;
use futures::StreamExt;
use object_store::aws::AmazonS3Builder;
use object_store::path::Path as StorePath;
use object_store::{ObjectStore, ObjectStoreExt, PutPayload};

use crate::error::HistoryError;
use crate::record::{HistoryRecord, history_path};
use crate::store::HistoryStore;

/// Configuration for S3-compatible storage backends (AWS S3, MinIO, Cloudflare R2).
pub struct S3Config {
    /// S3 bucket name.
    pub bucket: String,
    /// AWS region (e.g., "us-east-1"). Required even for MinIO.
    pub region: String,
    /// Access key ID (e.g., "minioadmin" for MinIO defaults).
    pub access_key_id: String,
    /// Secret access key (e.g., "minioadmin" for MinIO defaults).
    pub secret_access_key: String,
    /// Custom endpoint URL for MinIO or Cloudflare R2. None = standard AWS S3.
    pub endpoint: Option<String>,
    /// Allow HTTP (non-TLS) connections. Use `true` for local MinIO.
    pub allow_http: bool,
}

/// S3-compatible history store backed by `object_store::AmazonS3`.
///
/// Supports AWS S3, MinIO, and Cloudflare R2 via the `endpoint` override in `S3Config`.
/// Path-style requests are used (required by MinIO and R2).
pub struct S3HistoryStore {
    inner: object_store::aws::AmazonS3,
}

impl S3HistoryStore {
    /// Create a new `S3HistoryStore` from the given config.
    ///
    /// For MinIO, set `endpoint` to the server URL (e.g., `"http://127.0.0.1:9000"`)
    /// and `allow_http = true`. For AWS S3, leave `endpoint` as `None`.
    pub fn new(config: S3Config) -> Result<Self, HistoryError> {
        let mut builder = AmazonS3Builder::new()
            .with_bucket_name(&config.bucket)
            .with_region(&config.region)
            .with_access_key_id(&config.access_key_id)
            .with_secret_access_key(&config.secret_access_key);

        if let Some(endpoint) = &config.endpoint {
            builder = builder
                .with_endpoint(endpoint)
                .with_allow_http(config.allow_http)
                // Path-style requests are required for MinIO and Cloudflare R2.
                // Virtual-hosted-style (bucket.hostname) breaks with custom endpoints.
                .with_virtual_hosted_style_request(false);
        }

        let inner = builder
            .build()
            .map_err(|e| HistoryError::Init(e.to_string()))?;

        Ok(Self { inner })
    }
}

#[async_trait]
impl HistoryStore for S3HistoryStore {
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
#[path = "s3_test.rs"]
mod tests;
