use axum::Json;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use hiveplane_core::types::agent::AgentSpec;
use hiveplane_core::types::task::AgentTaskSpec;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::validate;

// ── AdmissionReview request types ────────────────────────────────────────────

#[derive(Deserialize, Debug)]
pub struct AdmissionReview {
    pub request: Option<AdmissionRequest>,
}

#[derive(Deserialize, Debug)]
pub struct AdmissionRequest {
    pub uid: String,
    pub kind: GroupVersionKind,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub namespace: Option<String>,
    pub operation: String,
    #[serde(default)]
    pub object: Option<serde_json::Value>,
}

#[derive(Deserialize, Debug)]
pub struct GroupVersionKind {
    pub group: String,
    pub version: String,
    pub kind: String,
}

// ── AdmissionReview response types ───────────────────────────────────────────

#[derive(Serialize)]
pub struct AdmissionReviewResponse {
    #[serde(rename = "apiVersion")]
    pub api_version: &'static str,
    pub kind: &'static str,
    pub response: AdmissionResponse,
}

#[derive(Serialize)]
pub struct AdmissionResponse {
    pub uid: String,
    pub allowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<AdmissionStatus>,
}

#[derive(Serialize)]
pub struct AdmissionStatus {
    pub message: String,
}

// ── Handler ───────────────────────────────────────────────────────────────────

/// POST /validate
/// Kubernetes sends an AdmissionReview; we validate the spec and respond.
pub async fn validate_handler(Json(review): Json<AdmissionReview>) -> impl IntoResponse {
    let Some(req) = review.request else {
        return (
            StatusCode::BAD_REQUEST,
            Json(admission_error("", "missing request field")),
        );
    };

    let uid = req.uid.clone();
    let kind = &req.kind.kind;

    let errors = match kind.as_str() {
        "Agent" => validate_object::<AgentSpec>(&req, validate::validate_agent),
        "AgentTask" => validate_object::<AgentTaskSpec>(&req, validate::validate_agent_task),
        other => {
            warn!(kind = %other, "unknown kind in admission review, allowing");
            vec![]
        }
    };

    if errors.is_empty() {
        info!(uid = %uid, kind = %kind, name = %req.name, "admission: allowed");
        (StatusCode::OK, Json(admission_allow(uid)))
    } else {
        let msg = errors.join("; ");
        warn!(uid = %uid, kind = %kind, name = %req.name, errors = %msg, "admission: denied");
        (StatusCode::OK, Json(admission_deny(uid, msg)))
    }
}

fn validate_object<T: serde::de::DeserializeOwned>(
    req: &AdmissionRequest,
    validator: fn(&T) -> Vec<String>,
) -> Vec<String> {
    let Some(object) = &req.object else {
        return vec!["missing object in request".to_string()];
    };

    let spec_value = object
        .get("spec")
        .cloned()
        .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

    match serde_json::from_value::<T>(spec_value) {
        Ok(spec) => validator(&spec),
        Err(e) => vec![format!("failed to parse spec: {e}")],
    }
}

fn admission_allow(uid: String) -> AdmissionReviewResponse {
    AdmissionReviewResponse {
        api_version: "admission.k8s.io/v1",
        kind: "AdmissionReview",
        response: AdmissionResponse {
            uid,
            allowed: true,
            status: None,
        },
    }
}

fn admission_deny(uid: String, message: String) -> AdmissionReviewResponse {
    AdmissionReviewResponse {
        api_version: "admission.k8s.io/v1",
        kind: "AdmissionReview",
        response: AdmissionResponse {
            uid,
            allowed: false,
            status: Some(AdmissionStatus { message }),
        },
    }
}

fn admission_error(uid: &str, message: &str) -> AdmissionReviewResponse {
    admission_deny(uid.to_string(), message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::post;
    use tower::ServiceExt;

    fn webhook_app() -> Router {
        Router::new().route("/validate", post(validate_handler))
    }

    fn make_review(kind: &str, spec: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "request": {
                "uid": "test-uid",
                "kind": {"group": "hiveplane.dev", "version": "v1alpha1", "kind": kind},
                "name": "test-resource",
                "namespace": "default",
                "operation": "CREATE",
                "object": {"spec": spec}
            }
        })
    }

    async fn post_validate(app: Router, body: serde_json::Value) -> axum::response::Response {
        app.oneshot(
            Request::post("/validate")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn valid_agent_is_allowed() {
        let review = make_review(
            "Agent",
            serde_json::json!({
                "template": {"image": "my-agent:v1", "runtime": "python"}
            }),
        );
        let resp = post_validate(webhook_app(), review).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value =
            serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["response"]["allowed"], serde_json::json!(true));
    }

    #[tokio::test]
    async fn agent_with_empty_image_is_denied() {
        let review = make_review(
            "Agent",
            serde_json::json!({
                "template": {"image": "", "runtime": "python"}
            }),
        );
        let resp = post_validate(webhook_app(), review).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value =
            serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["response"]["allowed"], serde_json::json!(false));
        assert!(
            body["response"]["status"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("image")
        );
    }

    #[tokio::test]
    async fn unknown_kind_is_allowed_permissively() {
        let review = make_review("UnknownKind", serde_json::json!({}));
        let resp = post_validate(webhook_app(), review).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value =
            serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["response"]["allowed"], serde_json::json!(true));
    }

    #[tokio::test]
    async fn missing_request_returns_bad_request() {
        let review = serde_json::json!({});
        let resp = post_validate(webhook_app(), review).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }
}
