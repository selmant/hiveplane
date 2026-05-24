use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("invalid request: {0}")]
    BadRequest(String),
    #[error("{error}")]
    Validation {
        error: String,
        validation_errors: Vec<ValidationErrorDetail>,
    },
    #[error("unauthorized")]
    Unauthorized,
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("too many requests: {0}")]
    TooManyRequests(String),
    #[error("internal server error")]
    Internal,
}

impl ApiError {
    pub fn validation(
        error: impl Into<String>,
        validation_errors: Vec<ValidationErrorDetail>,
    ) -> Self {
        Self::Validation {
            error: error.into(),
            validation_errors,
        }
    }
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationErrorDetail {
    pub field: String,
    pub message: String,
}

impl ValidationErrorDetail {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationErrorResponse {
    pub error: String,
    pub validation_errors: Vec<ValidationErrorDetail>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Validation { .. } => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::TooManyRequests(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };

        match self {
            Self::Validation {
                error,
                validation_errors,
            } => (
                status,
                Json(ValidationErrorResponse {
                    error,
                    validation_errors,
                }),
            )
                .into_response(),
            other => (
                status,
                Json(ErrorResponse {
                    error: other.to_string(),
                }),
            )
                .into_response(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, response::IntoResponse};
    use serde_json::Value;

    #[tokio::test]
    async fn validation_errors_serialize_field_details() {
        let response = ApiError::validation(
            "invalid Agent spec",
            vec![ValidationErrorDetail::new(
                "spec.template.image",
                "agent image must be specified",
            )],
        )
        .into_response();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should read");
        let body: Value = serde_json::from_slice(&body).expect("response body should parse");

        assert_eq!(body["error"], "invalid Agent spec");
        assert_eq!(body["validation_errors"][0]["field"], "spec.template.image");
        assert_eq!(
            body["validation_errors"][0]["message"],
            "agent image must be specified"
        );
    }

    #[tokio::test]
    async fn simple_bad_request_keeps_legacy_shape() {
        let response =
            ApiError::BadRequest("namespace must not be empty".to_string()).into_response();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should read");
        let body: Value = serde_json::from_slice(&body).expect("response body should parse");

        assert_eq!(
            body["error"],
            "invalid request: namespace must not be empty"
        );
        assert!(body.get("validation_errors").is_none());
    }
}
