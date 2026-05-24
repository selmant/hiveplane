use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use serde::de::DeserializeOwned;
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

pub struct IyzicoClient {
    client: reqwest::Client,
    api_key: String,
    secret_key: String,
    base_url: String,
}

impl IyzicoClient {
    pub fn new(api_key: String, secret_key: String, base_url: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            secret_key,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    pub async fn post_json<TReq, TResp>(&self, path: &str, payload: &TReq) -> anyhow::Result<TResp>
    where
        TReq: serde::Serialize,
        TResp: DeserializeOwned,
    {
        let body = serde_json::to_string(payload).context("failed to serialize iyzico payload")?;
        let random_key = random_key();
        let headers = self.build_headers(path, &body, &random_key)?;

        let response = self
            .client
            .post(format!("{}{}", self.base_url, path))
            .headers(headers)
            .body(body)
            .send()
            .await
            .context("iyzico request failed")?;

        read_response(response).await
    }

    pub async fn get<TResp>(&self, path: &str) -> anyhow::Result<TResp>
    where
        TResp: DeserializeOwned,
    {
        let random_key = random_key();
        let headers = self.build_headers(path, "", &random_key)?;

        let response = self
            .client
            .get(format!("{}{}", self.base_url, path))
            .headers(headers)
            .send()
            .await
            .context("iyzico request failed")?;

        read_response(response).await
    }

    fn build_headers(&self, path: &str, body: &str, random_key: &str) -> anyhow::Result<HeaderMap> {
        let signature = sign_request(&self.secret_key, random_key, path, body)?;
        let authorization = authorization_value(&self.api_key, random_key, &signature);

        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&authorization).context("authorization must be ASCII")?,
        );
        headers.insert(
            "x-iyzi-rnd",
            HeaderValue::from_str(random_key).context("random key must be ASCII")?,
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }
}

fn sign_request(
    secret_key: &str,
    random_key: &str,
    path: &str,
    body: &str,
) -> anyhow::Result<String> {
    let payload = format!("{random_key}{path}{body}");
    let mut mac =
        HmacSha256::new_from_slice(secret_key.as_bytes()).context("invalid iyzico secret key")?;
    mac.update(payload.as_bytes());
    let digest = mac.finalize().into_bytes();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn authorization_value(api_key: &str, random_key: &str, signature: &str) -> String {
    let raw = format!("apiKey:{api_key}&randomKey:{random_key}&signature:{signature}");
    format!("IYZWSv2 {}", STANDARD.encode(raw.as_bytes()))
}

fn random_key() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("{millis}{}", uuid::Uuid::new_v4().simple())
}

async fn read_response<TResp>(response: reqwest::Response) -> anyhow::Result<TResp>
where
    TResp: DeserializeOwned,
{
    let status = response.status();
    let body = response
        .text()
        .await
        .context("iyzico response body unavailable")?;
    if !status.is_success() {
        anyhow::bail!("iyzico API error {status}: {body}");
    }

    serde_json::from_str(&body).context("iyzico response was not valid JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorization_uses_documented_shape() {
        let signature = sign_request(
            "secret",
            "123456789",
            "/payment/bin/check",
            "{\"bin\":\"1\"}",
        )
        .expect("signature should build");
        assert_eq!(signature.len(), 64);

        let authorization = authorization_value("sandbox-key", "123456789", &signature);
        assert!(authorization.starts_with("IYZWSv2 "));
    }
}
