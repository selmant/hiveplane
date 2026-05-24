use hmac::{Hmac, Mac};
use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::minio::MinIO;
use time::OffsetDateTime;

use crate::record::{BudgetSnapshot, HistoryRecord, history_path};
use crate::s3::{S3Config, S3HistoryStore};
use crate::store::HistoryStore;

const S3_TEST_GATE_ENV: &str = "HIVEPLANE_HISTORY_S3_TESTS";
const MINIO_ACCESS_KEY: &str = "minioadmin";
const MINIO_SECRET_KEY: &str = "minioadmin";
const MINIO_REGION: &str = "us-east-1";
const MINIO_SERVICE: &str = "s3";
const HISTORY_BUCKET: &str = "history";

fn s3_tests_enabled() -> bool {
    std::env::var(S3_TEST_GATE_ENV)
        .map(|value| matches!(value.to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

fn should_skip_s3_test() -> bool {
    if s3_tests_enabled() {
        return false;
    }

    eprintln!(
        "Skipping container-backed S3 history test. Set {}=1 to enable.",
        S3_TEST_GATE_ENV
    );
    true
}

/// Start a MinIO container, pre-create the "history" bucket,
/// and return an S3HistoryStore connected to it.
async fn setup_minio_store() -> (S3HistoryStore, impl std::any::Any) {
    let container = MinIO::default()
        .start()
        .await
        .expect("start MinIO container");

    let port = container
        .get_host_port_ipv4(9000)
        .await
        .expect("get MinIO port");

    let endpoint = format!("http://127.0.0.1:{port}");
    ensure_minio_bucket(&endpoint, HISTORY_BUCKET)
        .await
        .expect("create history bucket");

    let store_config = S3Config {
        bucket: HISTORY_BUCKET.to_string(),
        region: MINIO_REGION.to_string(),
        access_key_id: MINIO_ACCESS_KEY.to_string(),
        secret_access_key: MINIO_SECRET_KEY.to_string(),
        endpoint: Some(endpoint),
        allow_http: true,
    };

    let store = S3HistoryStore::new(store_config).expect("create S3HistoryStore");

    // Return container to keep it alive for the duration of the test
    (store, container)
}

async fn ensure_minio_bucket(
    endpoint: &str,
    bucket: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = OffsetDateTime::now_utc();
    let amz_date = format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        timestamp.year(),
        u8::from(timestamp.month()),
        timestamp.day(),
        timestamp.hour(),
        timestamp.minute(),
        timestamp.second()
    );
    let date_stamp = &amz_date[..8];
    let payload_hash = hex_sha256(b"");
    let bucket_path = format!("/{bucket}");

    let url = format!("{endpoint}{bucket_path}");
    let host = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
        .unwrap_or(endpoint);

    let canonical_headers =
        format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request =
        format!("PUT\n{bucket_path}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}");
    let credential_scope = format!("{date_stamp}/{MINIO_REGION}/{MINIO_SERVICE}/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{}",
        hex_sha256(canonical_request.as_bytes())
    );
    let signing_key = signing_key(date_stamp, MINIO_REGION, MINIO_SERVICE, MINIO_SECRET_KEY);
    let signature = hmac_sha256_hex(&signing_key, string_to_sign.as_bytes());
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={MINIO_ACCESS_KEY}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    let response = reqwest::Client::new()
        .put(url)
        .header("host", host)
        .header("x-amz-content-sha256", payload_hash)
        .header("x-amz-date", amz_date)
        .header("authorization", authorization)
        .send()
        .await?;

    if response.status() == StatusCode::OK || response.status() == StatusCode::CONFLICT {
        return Ok(());
    }

    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    Err(format!("unexpected MinIO create-bucket response {status}: {body}").into())
}

fn signing_key(date_stamp: &str, region: &str, service: &str, secret: &str) -> Vec<u8> {
    let date_key = hmac_sha256(format!("AWS4{secret}").as_bytes(), date_stamp.as_bytes());
    let region_key = hmac_sha256(&date_key, region.as_bytes());
    let service_key = hmac_sha256(&region_key, service.as_bytes());
    hmac_sha256(&service_key, b"aws4_request")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn hmac_sha256_hex(key: &[u8], data: &[u8]) -> String {
    hex_bytes(&hmac_sha256(key, data))
}

fn hex_sha256(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_bytes(&hasher.finalize())
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn make_record(
    namespace: &str,
    agent: &str,
    task: &str,
    attempt: u32,
    epoch_ms: u64,
) -> HistoryRecord {
    let mut record = HistoryRecord::new(namespace, agent, task, attempt);
    record.epoch_ms = epoch_ms;
    record
}

// ============ Write / Read Round-Trip ============

#[tokio::test]
async fn test_s3_write_read_roundtrip() {
    if should_skip_s3_test() {
        return;
    }

    let (store, _container) = setup_minio_store().await;

    let mut record = make_record("default", "myagent", "task-1", 0, 1711234567000);
    record.budget_snapshot = Some(BudgetSnapshot {
        tokens_used: 500,
        cost_used_usd: 0.001,
        budget_action: None,
    });

    store.write(&record).await.expect("write to MinIO");

    let path = history_path("default", "myagent", "task-1", 0, 1711234567000);
    let read_back = store.read(&path).await.expect("read from MinIO");

    assert_eq!(read_back.schema_version, "v1");
    assert_eq!(read_back.namespace, "default");
    assert_eq!(read_back.agent, "myagent");
    assert_eq!(read_back.task, "task-1");
    assert_eq!(read_back.attempt, 0);
    assert_eq!(read_back.epoch_ms, 1711234567000);

    let snapshot = read_back.budget_snapshot.expect("budget snapshot");
    assert_eq!(snapshot.tokens_used, 500);
}

// ============ List Returns Both Paths ============

#[tokio::test]
async fn test_s3_list_returns_both_records() {
    if should_skip_s3_test() {
        return;
    }

    let (store, _container) = setup_minio_store().await;

    let record1 = make_record("ns", "agent", "task-a", 0, 1000);
    let record2 = make_record("ns", "agent", "task-b", 1, 2000);

    store.write(&record1).await.expect("write record1");
    store.write(&record2).await.expect("write record2");

    let paths = store.list("ns/agent").await.expect("list");

    assert_eq!(paths.len(), 2, "expected 2 paths, got: {paths:?}");

    let path1 = history_path("ns", "agent", "task-a", 0, 1000);
    let path2 = history_path("ns", "agent", "task-b", 1, 2000);

    assert!(
        paths.iter().any(|p| p.ends_with(&path1) || p == &path1),
        "path1 not found in: {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.ends_with(&path2) || p == &path2),
        "path2 not found in: {paths:?}"
    );
}

// ============ Delete Then Read Returns NotFound ============

#[tokio::test]
async fn test_s3_delete_then_read_returns_not_found() {
    if should_skip_s3_test() {
        return;
    }

    let (store, _container) = setup_minio_store().await;

    let record = make_record("ns", "agent", "task-del", 0, 1711234567000);
    store.write(&record).await.expect("write");

    let path = history_path("ns", "agent", "task-del", 0, 1711234567000);
    store.delete(&path).await.expect("delete");

    let result = store.read(&path).await;
    assert!(
        matches!(result, Err(crate::error::HistoryError::NotFound(_))),
        "expected NotFound, got: {result:?}"
    );
}

// ============ Read Nonexistent Returns NotFound ============

#[tokio::test]
async fn test_s3_read_nonexistent_returns_not_found() {
    if should_skip_s3_test() {
        return;
    }

    let (store, _container) = setup_minio_store().await;

    let result = store.read("nonexistent/path/record.jsonl").await;
    assert!(
        matches!(result, Err(crate::error::HistoryError::NotFound(_))),
        "expected NotFound, got: {result:?}"
    );
}
