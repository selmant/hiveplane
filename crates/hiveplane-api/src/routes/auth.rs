use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, post},
};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use tracing::warn;
use uuid::Uuid;

use crate::{
    auth::{
        login_throttle::LoginThrottleDecision,
        password,
        session::{self, OwnerSessionSeed},
    },
    db::{
        models::{CreateCompanyWithOwner, NewCompany, NewOwnerUser},
        repo::RepoError,
    },
    error::{ApiError, ValidationErrorDetail},
    state::AppState,
};

const MIN_OWNER_PASSWORD_LEN: usize = 12;
const MAX_OWNER_PASSWORD_LEN: usize = 128;

#[derive(Debug, Deserialize)]
pub struct CreateCompanyRequest {
    pub display_name: String,
    pub slug: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SessionIdentityResponse {
    pub user_id: Uuid,
    pub company_id: Uuid,
    pub email: String,
}

impl From<session::OwnerSession> for SessionIdentityResponse {
    fn from(value: session::OwnerSession) -> Self {
        Self {
            user_id: value.user_id,
            company_id: value.company_id,
            email: value.email,
        }
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // POST /v1/companies
        .route("/companies", post(create_company))
        // POST /v1/sessions
        .route("/sessions", post(login))
        // DELETE /v1/sessions/current
        // GET /v1/sessions/current
        .route("/sessions/current", delete(logout).get(current_session))
}

pub async fn create_company(
    State(state): State<Arc<AppState>>,
    session: Session,
    Json(request): Json<CreateCompanyRequest>,
) -> Result<(StatusCode, Json<SessionIdentityResponse>), ApiError> {
    let display_name = request.display_name.trim();
    if display_name.is_empty() {
        return Err(ApiError::BadRequest(
            "display_name must not be empty".to_string(),
        ));
    }

    let slug = normalize_slug(&request.slug).ok_or_else(|| {
        ApiError::BadRequest("slug must be lowercase alphanumeric or '-'".to_string())
    })?;

    let normalized_email = normalize_email(&request.email).ok_or_else(|| {
        ApiError::BadRequest("email must be normalized to a valid address".to_string())
    })?;

    validate_owner_password(&request.password)?;

    let password_hash =
        password::hash_password(&request.password).map_err(|_| ApiError::Internal)?;

    let owner_context = state
        .db
        .create_company_with_owner(CreateCompanyWithOwner {
            company: NewCompany {
                display_name: display_name.to_string(),
                slug,
            },
            owner: NewOwnerUser {
                email_normalized: normalized_email,
                password_hash,
            },
        })
        .await
        .map_err(map_repo_create_error)?;

    let owner_session = session::start_owner_session(
        &session,
        state.config.as_ref(),
        OwnerSessionSeed {
            user_id: owner_context.user.id,
            company_id: owner_context.company.id,
            email: owner_context.user.email_normalized.clone(),
        },
    )
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok((StatusCode::CREATED, Json(owner_session.into())))
}

pub async fn login(
    State(state): State<Arc<AppState>>,
    session: Session,
    Json(request): Json<LoginRequest>,
) -> Result<Json<SessionIdentityResponse>, ApiError> {
    let login_key = login_key(&request.email);
    match state.login_throttle.check(&login_key) {
        LoginThrottleDecision::Allow => {}
        LoginThrottleDecision::Backoff(delay) => {
            warn!(
                email = %login_key,
                backoff_secs = delay.as_secs(),
                "login attempt throttled"
            );
            return Err(ApiError::TooManyRequests(
                "too many login attempts; try again later".to_string(),
            ));
        }
    }

    let Some(normalized_email) = normalize_email(&request.email) else {
        return Err(register_login_failure(state.as_ref(), &login_key));
    };
    if request.password.trim().is_empty() {
        return Err(register_login_failure(state.as_ref(), &login_key));
    }

    let Some(user) = state
        .db
        .find_user_by_email(&normalized_email)
        .await
        .map_err(map_repo_read_error)?
    else {
        return Err(register_login_failure(state.as_ref(), &login_key));
    };

    let is_valid_password = password::verify_password(&request.password, &user.password_hash)
        .map_err(|_| ApiError::Internal)?;
    if !is_valid_password {
        return Err(register_login_failure(state.as_ref(), &login_key));
    }
    state.login_throttle.record_success(&login_key);

    let owner_session = session::start_owner_session(
        &session,
        state.config.as_ref(),
        OwnerSessionSeed {
            user_id: user.id,
            company_id: user.company_id,
            email: user.email_normalized,
        },
    )
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(owner_session.into()))
}

pub async fn logout(session: Session) -> Result<StatusCode, ApiError> {
    session::clear_owner_session(&session)
        .await
        .map_err(|_| ApiError::Internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn current_session(
    State(state): State<Arc<AppState>>,
    session: Session,
) -> Result<Json<SessionIdentityResponse>, ApiError> {
    let Some(active_session) = session::current_owner_session(&session)
        .await
        .map_err(|_| ApiError::Internal)?
    else {
        return Err(unauthorized());
    };

    let Some(owner_context) = state
        .db
        .find_owner_context(active_session.user_id, active_session.company_id)
        .await
        .map_err(map_repo_read_error)?
    else {
        session::clear_owner_session(&session)
            .await
            .map_err(|_| ApiError::Internal)?;
        return Err(unauthorized());
    };

    Ok(Json(SessionIdentityResponse {
        user_id: owner_context.user.id,
        company_id: owner_context.company.id,
        email: owner_context.user.email_normalized,
    }))
}

fn normalize_email(email: &str) -> Option<String> {
    let normalized = email.trim().to_ascii_lowercase();
    let at_index = normalized.find('@')?;
    if at_index == 0 || at_index + 1 >= normalized.len() {
        return None;
    }
    Some(normalized)
}

fn login_key(email: &str) -> String {
    let trimmed = email.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        "__empty__".to_string()
    } else {
        trimmed
    }
}

fn validate_owner_password(password: &str) -> Result<(), ApiError> {
    let length = password.chars().count();
    let has_lower = password.chars().any(|ch| ch.is_ascii_lowercase());
    let has_upper = password.chars().any(|ch| ch.is_ascii_uppercase());
    let has_digit = password.chars().any(|ch| ch.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|ch| ch.is_ascii_punctuation() || ch.is_ascii_whitespace());
    let character_classes = [has_lower, has_upper, has_digit, has_symbol]
        .into_iter()
        .filter(|present| *present)
        .count();

    let mut errors = Vec::new();
    if length < MIN_OWNER_PASSWORD_LEN {
        errors.push(ValidationErrorDetail::new(
            "password",
            format!("must be at least {MIN_OWNER_PASSWORD_LEN} characters long"),
        ));
    }
    if length > MAX_OWNER_PASSWORD_LEN {
        errors.push(ValidationErrorDetail::new(
            "password",
            format!("must be at most {MAX_OWNER_PASSWORD_LEN} characters long"),
        ));
    }
    if password.trim().is_empty() {
        errors.push(ValidationErrorDetail::new(
            "password",
            "must not be blank or whitespace-only",
        ));
    }
    if character_classes < 3 {
        errors.push(ValidationErrorDetail::new(
            "password",
            "must include at least three of: lowercase, uppercase, digit, symbol",
        ));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::validation("invalid owner password", errors))
    }
}

fn register_login_failure(state: &AppState, login_key: &str) -> ApiError {
    match state.login_throttle.record_failure(login_key) {
        LoginThrottleDecision::Allow => {
            warn!(email = %login_key, "login failed");
            unauthorized()
        }
        LoginThrottleDecision::Backoff(delay) => {
            warn!(
                email = %login_key,
                backoff_secs = delay.as_secs(),
                "login failed and entered backoff"
            );
            ApiError::TooManyRequests("too many login attempts; try again later".to_string())
        }
    }
}

fn normalize_slug(slug: &str) -> Option<String> {
    let normalized = slug.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }

    if normalized.starts_with('-') || normalized.ends_with('-') {
        return None;
    }

    normalized
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        .then_some(normalized)
}

fn unauthorized() -> ApiError {
    ApiError::Unauthorized
}

fn map_repo_create_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_) => {
            ApiError::Conflict("workspace or owner already exists".to_string())
        }
        RepoError::Credential(_) => ApiError::Internal,
        RepoError::Serialization(_) => ApiError::Internal,
        RepoError::Sqlx(_) => ApiError::Internal,
    }
}

fn map_repo_read_error(error: RepoError) -> ApiError {
    match error {
        RepoError::Conflict(_)
        | RepoError::Credential(_)
        | RepoError::Serialization(_)
        | RepoError::Sqlx(_) => ApiError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, str::FromStr, sync::OnceLock};

    use axum::{
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode, header},
    };
    use serde_json::{Value, json};
    use tokio::sync::Mutex;
    use tower::ServiceExt;

    use crate::{Config, app::build_app, auth::session, db::postgres, state::AppState};

    mod test_support {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/mod.rs"));
    }

    fn docker_test_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn build_test_config(database_url: String) -> Config {
        Config {
            bind_addr: "127.0.0.1:0".parse().expect("test bind addr should parse"),
            database_url,
            session_cookie_name: "hiveplane_session".to_string(),
            session_cookie_secure: false,
            session_signing_secret:
                "dev-session-signing-secret-change-me-before-production-rotate-immediately"
                    .to_string(),
            session_inactivity_timeout_secs: 1800,
            session_max_age_secs: 604800,
            public_api_base_url: "http://127.0.0.1:8080".to_string(),
            bootstrap_chart_path: PathBuf::from("deploy/helm/hiveplane"),
            heartbeat_grace_secs: 90,
            billing: None,
        }
    }

    async fn build_test_app(database_url: String) -> Router {
        let config = build_test_config(database_url);
        let db = postgres::connect_and_migrate(&config.database_url)
            .await
            .expect("test database should migrate");
        session::migrate_session_store(db.agent())
            .await
            .expect("session store should migrate");
        build_app(Arc::new(AppState::with_db(config, db))).expect("test app must build")
    }

    async fn request_json(
        app: &Router,
        method: Method,
        uri: &str,
        payload: Value,
        cookie: Option<&str>,
    ) -> axum::response::Response {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");

        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }

        let request = builder
            .body(Body::from(payload.to_string()))
            .expect("json request should build");

        app.clone()
            .oneshot(request)
            .await
            .expect("route should respond")
    }

    async fn request_empty(
        app: &Router,
        method: Method,
        uri: &str,
        cookie: Option<&str>,
    ) -> axum::response::Response {
        let mut builder = Request::builder().method(method).uri(uri);

        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }

        let request = builder
            .body(Body::empty())
            .expect("empty request should build");

        app.clone()
            .oneshot(request)
            .await
            .expect("route should respond")
    }

    async fn json_body(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        serde_json::from_slice(&bytes).expect("body should be valid json")
    }

    fn session_cookie(response: &axum::response::Response) -> String {
        response
            .headers()
            .get(header::SET_COOKIE)
            .expect("set-cookie should be present")
            .to_str()
            .expect("set-cookie should be utf8")
            .split(';')
            .next()
            .expect("cookie pair should be present")
            .to_string()
    }

    #[tokio::test]
    async fn signup_success_starts_session() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let create_response = request_json(
            &app,
            Method::from_str("POST").expect("method should parse"),
            "/v1/companies",
            json!({
                "display_name": "Acme",
                "slug": "acme",
                "email": "Owner@Example.com",
                "password": "SuperSecret1!"
            }),
            None,
        )
        .await;

        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_cookie = session_cookie(&create_response);
        let create_body = json_body(create_response).await;
        assert_eq!(create_body["email"], json!("owner@example.com"));
        assert!(create_body["company_id"].as_str().is_some());
        assert!(create_body["user_id"].as_str().is_some());

        let current_response = request_empty(
            &app,
            Method::GET,
            "/v1/sessions/current",
            Some(&create_cookie),
        )
        .await;

        assert_eq!(current_response.status(), StatusCode::OK);
        let current_body = json_body(current_response).await;
        assert_eq!(current_body["email"], json!("owner@example.com"));
        assert_eq!(current_body["company_id"], create_body["company_id"]);
        assert_eq!(current_body["user_id"], create_body["user_id"]);
    }

    #[tokio::test]
    async fn login_success_starts_new_session() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let create_response = request_json(
            &app,
            Method::POST,
            "/v1/companies",
            json!({
                "display_name": "Delta",
                "slug": "delta",
                "email": "owner@delta.test",
                "password": "CorrectPassword1!"
            }),
            None,
        )
        .await;

        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_cookie = session_cookie(&create_response);
        let create_body = json_body(create_response).await;

        let logout_response = request_empty(
            &app,
            Method::DELETE,
            "/v1/sessions/current",
            Some(&create_cookie),
        )
        .await;
        assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

        let login_response = request_json(
            &app,
            Method::POST,
            "/v1/sessions",
            json!({
                "email": "OWNER@DELTA.TEST",
                "password": "CorrectPassword1!"
            }),
            None,
        )
        .await;

        assert_eq!(login_response.status(), StatusCode::OK);
        let login_cookie = session_cookie(&login_response);
        let login_body = json_body(login_response).await;
        assert_eq!(login_body["email"], json!("owner@delta.test"));
        assert_eq!(login_body["company_id"], create_body["company_id"]);
        assert_eq!(login_body["user_id"], create_body["user_id"]);

        let current_response = request_empty(
            &app,
            Method::GET,
            "/v1/sessions/current",
            Some(&login_cookie),
        )
        .await;
        assert_eq!(current_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn invalid_password_is_rejected_with_generic_401() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let create_response = request_json(
            &app,
            Method::POST,
            "/v1/companies",
            json!({
                "display_name": "Echo",
                "slug": "echo",
                "email": "owner@echo.test",
                "password": "CorrectPassword1!"
            }),
            None,
        )
        .await;
        assert_eq!(create_response.status(), StatusCode::CREATED);

        let login_response = request_json(
            &app,
            Method::POST,
            "/v1/sessions",
            json!({
                "email": "owner@echo.test",
                "password": "wrong-password"
            }),
            None,
        )
        .await;

        assert_eq!(login_response.status(), StatusCode::UNAUTHORIZED);
        let body = json_body(login_response).await;
        assert_eq!(body["error"], json!("unauthorized"));
    }

    #[tokio::test]
    async fn signup_rejects_weak_passwords() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let response = request_json(
            &app,
            Method::POST,
            "/v1/companies",
            json!({
                "display_name": "Weak",
                "slug": "weak",
                "email": "owner@weak.test",
                "password": "short"
            }),
            None,
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = json_body(response).await;
        assert_eq!(body["error"], json!("invalid owner password"));
        assert_eq!(body["validation_errors"][0]["field"], json!("password"));
    }

    #[tokio::test]
    async fn repeated_login_failures_trigger_backoff() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let create_response = request_json(
            &app,
            Method::POST,
            "/v1/companies",
            json!({
                "display_name": "Backoff",
                "slug": "backoff",
                "email": "owner@backoff.test",
                "password": "CorrectHorse1!"
            }),
            None,
        )
        .await;
        assert_eq!(create_response.status(), StatusCode::CREATED);

        for attempt in 1..=4 {
            let response = request_json(
                &app,
                Method::POST,
                "/v1/sessions",
                json!({
                    "email": "owner@backoff.test",
                    "password": "wrong-password"
                }),
                None,
            )
            .await;
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "attempt {attempt}"
            );
        }

        let throttled_response = request_json(
            &app,
            Method::POST,
            "/v1/sessions",
            json!({
                "email": "owner@backoff.test",
                "password": "wrong-password"
            }),
            None,
        )
        .await;

        assert_eq!(throttled_response.status(), StatusCode::TOO_MANY_REQUESTS);
        let body = json_body(throttled_response).await;
        assert_eq!(
            body["error"],
            json!("too many requests: too many login attempts; try again later")
        );
    }

    #[tokio::test]
    async fn logout_clears_current_session() {
        let _guard = docker_test_lock().lock().await;
        let harness = test_support::PostgresTestHarness::start()
            .await
            .expect("postgres harness should start");
        let app = build_test_app(harness.database_url).await;

        let create_response = request_json(
            &app,
            Method::POST,
            "/v1/companies",
            json!({
                "display_name": "Foxtrot",
                "slug": "foxtrot",
                "email": "owner@foxtrot.test",
                "password": "CorrectPassword1!"
            }),
            None,
        )
        .await;

        assert_eq!(create_response.status(), StatusCode::CREATED);
        let cookie = session_cookie(&create_response);

        let logout_response =
            request_empty(&app, Method::DELETE, "/v1/sessions/current", Some(&cookie)).await;
        assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

        let current_response =
            request_empty(&app, Method::GET, "/v1/sessions/current", Some(&cookie)).await;
        assert_eq!(current_response.status(), StatusCode::UNAUTHORIZED);
    }
}
