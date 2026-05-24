use axum::http::HeaderMap;
use tonic::metadata::MetadataMap;

#[derive(Debug, Clone)]
pub struct SharedToken {
    token: String,
}

impl SharedToken {
    pub fn new(token: String) -> anyhow::Result<Self> {
        if token.trim().is_empty() {
            anyhow::bail!("shared token must not be empty");
        }
        Ok(Self { token })
    }

    pub fn validate_http_headers(&self, headers: &HeaderMap) -> bool {
        headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| self.validate_authorization_value(value))
    }

    pub fn validate_grpc_metadata(&self, metadata: &MetadataMap) -> bool {
        metadata
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| self.validate_authorization_value(value))
    }

    fn validate_authorization_value(&self, value: &str) -> bool {
        let Some(candidate) = value.strip_prefix("Bearer ") else {
            return false;
        };
        constant_time_eq(candidate.as_bytes(), self.token.as_bytes())
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    for idx in 0..left.len().max(right.len()) {
        let l = left.get(idx).copied().unwrap_or(0);
        let r = right.get(idx).copied().unwrap_or(0);
        diff |= usize::from(l ^ r);
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::SharedToken;
    use axum::http::{HeaderMap, HeaderValue, header::AUTHORIZATION};
    use tonic::metadata::{MetadataMap, MetadataValue};

    #[test]
    fn rejects_empty_shared_token() {
        assert!(SharedToken::new("   ".into()).is_err());
    }

    #[test]
    fn validates_http_bearer_token() {
        let token = SharedToken::new("secret-token".into()).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_static("Bearer secret-token"),
        );

        assert!(token.validate_http_headers(&headers));

        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_static("Bearer wrong-token"),
        );
        assert!(!token.validate_http_headers(&headers));
    }

    #[test]
    fn validates_grpc_bearer_metadata() {
        let token = SharedToken::new("secret-token".into()).unwrap();
        let mut metadata = MetadataMap::new();
        metadata.insert(
            "authorization",
            MetadataValue::from_static("Bearer secret-token"),
        );

        assert!(token.validate_grpc_metadata(&metadata));

        metadata.insert("authorization", MetadataValue::from_static("secret-token"));
        assert!(!token.validate_grpc_metadata(&metadata));
    }
}
