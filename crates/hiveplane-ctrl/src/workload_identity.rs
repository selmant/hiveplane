use async_trait::async_trait;
use k8s_openapi::api::authentication::v1::{TokenReview, TokenReviewSpec};
use kube::{Api, Client, api::PostParams};

pub const WORKLOAD_TOKEN_METADATA_KEY: &str = "x-hiveplane-workload-token";
pub const CTRL_TOKEN_AUDIENCE: &str = "hiveplane-ctrl";

#[derive(Debug, thiserror::Error)]
pub enum WorkloadIdentityError {
    #[error("workload token is not authenticated")]
    Unauthenticated,
    #[error("workload token audience mismatch")]
    AudienceMismatch,
    #[error("workload identity mismatch: expected {expected}, got {actual}")]
    IdentityMismatch { expected: String, actual: String },
    #[error("token review failed: {0}")]
    ReviewFailed(String),
}

#[async_trait]
pub trait WorkloadIdentityVerifier: Send + Sync {
    async fn verify(
        &self,
        token: &str,
        namespace: &str,
        agent_id: &str,
    ) -> Result<(), WorkloadIdentityError>;
}

pub struct KubernetesTokenReviewVerifier {
    client: Client,
}

impl KubernetesTokenReviewVerifier {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl WorkloadIdentityVerifier for KubernetesTokenReviewVerifier {
    async fn verify(
        &self,
        token: &str,
        namespace: &str,
        agent_id: &str,
    ) -> Result<(), WorkloadIdentityError> {
        let reviews: Api<TokenReview> = Api::all(self.client.clone());
        let response = reviews
            .create(
                &PostParams::default(),
                &TokenReview {
                    spec: TokenReviewSpec {
                        token: Some(token.to_string()),
                        audiences: Some(vec![CTRL_TOKEN_AUDIENCE.to_string()]),
                    },
                    ..Default::default()
                },
            )
            .await
            .map_err(|err| WorkloadIdentityError::ReviewFailed(err.to_string()))?;
        validate_review_response(response, namespace, agent_id)
    }
}

fn validate_review_response(
    response: TokenReview,
    namespace: &str,
    agent_id: &str,
) -> Result<(), WorkloadIdentityError> {
    let status = response.status.ok_or_else(|| {
        WorkloadIdentityError::ReviewFailed("token review response missing status".into())
    })?;
    if status.authenticated != Some(true) {
        return Err(WorkloadIdentityError::Unauthenticated);
    }
    if !status.audiences.as_deref().is_some_and(|audiences| {
        audiences
            .iter()
            .any(|audience| audience == CTRL_TOKEN_AUDIENCE)
    }) {
        return Err(WorkloadIdentityError::AudienceMismatch);
    }
    let actual = status.user.and_then(|user| user.username).ok_or_else(|| {
        WorkloadIdentityError::ReviewFailed("token review missing username".into())
    })?;
    let expected = format!("system:serviceaccount:{namespace}:hiveplane-agent-{agent_id}");
    if actual != expected {
        return Err(WorkloadIdentityError::IdentityMismatch { expected, actual });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use k8s_openapi::api::authentication::v1::{TokenReviewStatus, UserInfo};

    fn review_with(
        authenticated: bool,
        audiences: Vec<&str>,
        username: Option<&str>,
    ) -> TokenReview {
        TokenReview {
            status: Some(TokenReviewStatus {
                authenticated: Some(authenticated),
                audiences: Some(audiences.into_iter().map(str::to_string).collect()),
                user: username.map(|username| UserInfo {
                    username: Some(username.to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn accepts_matching_service_account_identity_and_audience() {
        let review = review_with(
            true,
            vec![CTRL_TOKEN_AUDIENCE],
            Some("system:serviceaccount:default:hiveplane-agent-agent-a"),
        );

        assert!(validate_review_response(review, "default", "agent-a").is_ok());
    }

    #[test]
    fn rejects_wrong_audience() {
        let review = review_with(
            true,
            vec!["kubernetes.default.svc"],
            Some("system:serviceaccount:default:hiveplane-agent-agent-a"),
        );

        assert!(matches!(
            validate_review_response(review, "default", "agent-a"),
            Err(WorkloadIdentityError::AudienceMismatch)
        ));
    }

    #[test]
    fn rejects_mismatched_service_account_identity() {
        let review = review_with(
            true,
            vec![CTRL_TOKEN_AUDIENCE],
            Some("system:serviceaccount:default:hiveplane-agent-agent-b"),
        );

        assert!(matches!(
            validate_review_response(review, "default", "agent-a"),
            Err(WorkloadIdentityError::IdentityMismatch { .. })
        ));
    }
}
