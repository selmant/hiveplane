use std::{collections::HashMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{Form, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::current_owner::CurrentOwner,
    billing::{BillingBuyer, split_buyer_name},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct InitializeCheckoutRequest {
    pub plan_id: String,
    pub buyer_name: String,
    pub phone: String,
}

#[derive(Debug, Serialize)]
pub struct InitializeCheckoutResponse {
    pub checkout_url: String,
    pub token: String,
    pub plan_id: String,
}

const BILLING_TOKEN_COOKIE: &str = "hiveplane_billing_checkout";
const BILLING_TOKEN_COOKIE_TTL_SECS: i64 = 600;

#[derive(Debug, Default, Deserialize)]
pub struct FinalizeCheckoutRequest {
    pub token: Option<String>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/billing/checkout", post(initialize_checkout))
        .route("/billing/checkout/finalize", post(finalize_checkout))
        .route(
            "/billing/hosted-return",
            get(hosted_return_get).post(hosted_return_post),
        )
}

async fn initialize_checkout(
    State(state): State<Arc<AppState>>,
    current_owner: CurrentOwner,
    Json(request): Json<InitializeCheckoutRequest>,
) -> Result<(StatusCode, Json<InitializeCheckoutResponse>), ApiError> {
    if !state.billing.enabled() {
        return Err(ApiError::Conflict("billing is disabled".to_string()));
    }

    let owner_context = state
        .db
        .find_owner_context(current_owner.user_id, current_owner.company_id)
        .await
        .map_err(map_billing_error)?
        .ok_or(ApiError::Unauthorized)?;

    let buyer_name = request.buyer_name.trim();
    let phone = request.phone.trim();
    if buyer_name.is_empty() || phone.is_empty() {
        return Err(ApiError::BadRequest(
            "buyer_name and phone must not be empty".to_string(),
        ));
    }
    let (name, surname) = split_buyer_name(buyer_name);

    let checkout = state
        .billing
        .initialize_checkout(
            owner_context.company.id,
            request.plan_id.trim(),
            BillingBuyer {
                name,
                surname,
                email: owner_context.user.email_normalized,
                phone: phone.to_string(),
                company_display_name: owner_context.company.display_name,
            },
        )
        .await
        .map_err(map_billing_error)?;

    Ok((
        StatusCode::CREATED,
        Json(InitializeCheckoutResponse {
            checkout_url: checkout.checkout_url,
            token: checkout.token,
            plan_id: checkout.plan_id,
        }),
    ))
}

async fn finalize_checkout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    current_owner: CurrentOwner,
    Json(request): Json<FinalizeCheckoutRequest>,
) -> Response {
    let billing_cookie = headers_cookie_value(&headers).and_then(find_billing_token_cookie);

    if !state.billing.enabled() {
        return attach_billing_cookie(
            ApiError::Conflict("billing is disabled".to_string()).into_response(),
            clear_billing_token_cookie(state.config.session_cookie_secure),
        );
    }

    let token = match read_cookie_token(&request, headers_cookie_value(&headers)) {
        Some(token) => token,
        None => {
            return attach_billing_cookie(
                ApiError::BadRequest("checkout token is required".to_string()).into_response(),
                clear_billing_token_cookie(state.config.session_cookie_secure),
            );
        }
    };

    let response = match state
        .billing
        .finalize_checkout(current_owner.company_id, &token)
        .await
    {
        Ok(result) => Json(result).into_response(),
        Err(error) => map_billing_error(error).into_response(),
    };

    if billing_cookie.is_some() {
        attach_billing_cookie(
            response,
            clear_billing_token_cookie(state.config.session_cookie_secure),
        )
    } else {
        response
    }
}

fn map_billing_error(error: impl std::fmt::Display) -> ApiError {
    let message = error.to_string();
    if message.contains("unknown billing plan")
        || message.contains("must not be empty")
        || message.contains("checkout session not found")
        || message.contains("does not belong")
    {
        ApiError::BadRequest(message)
    } else {
        ApiError::Internal
    }
}

async fn hosted_return_get(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    hosted_return_response(state.config.session_cookie_secure, &params)
}

async fn hosted_return_post(
    State(state): State<Arc<AppState>>,
    Form(params): Form<HashMap<String, String>>,
) -> Response {
    hosted_return_response(state.config.session_cookie_secure, &params)
}

fn hosted_return_response(cookie_secure: bool, params: &HashMap<String, String>) -> Response {
    let (location, token) = hosted_return_payload(params);
    let response = Redirect::to(&location).into_response();
    match token {
        Some(token) => attach_billing_cookie(response, billing_token_cookie(&token, cookie_secure)),
        None => attach_billing_cookie(response, clear_billing_token_cookie(cookie_secure)),
    }
}

#[cfg(test)]
fn hosted_return_location(params: &HashMap<String, String>) -> String {
    hosted_return_payload(params).0
}

fn hosted_return_payload(params: &HashMap<String, String>) -> (String, Option<String>) {
    let token = params
        .get("token")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let mut next = vec![];
    for key in ["status", "conversationId", "errorMessage"] {
        if let Some(value) = params.get(key).filter(|value| !value.trim().is_empty()) {
            next.push(format!("{key}={}", urlencoding::encode(value)));
        }
    }

    let location = if next.is_empty() {
        "/billing/return?status=failure".to_string()
    } else {
        format!("/billing/return?{}", next.join("&"))
    };

    (location, token)
}

fn read_cookie_token(
    request: &FinalizeCheckoutRequest,
    cookie_header: Option<&str>,
) -> Option<String> {
    request
        .token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| cookie_header.and_then(find_billing_token_cookie))
}

fn headers_cookie_value(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
}

fn find_billing_token_cookie(cookie_header: &str) -> Option<String> {
    cookie_header.split(';').map(str::trim).find_map(|part| {
        let (name, value) = part.split_once('=')?;
        if name == BILLING_TOKEN_COOKIE {
            urlencoding::decode(value)
                .ok()
                .map(|value| value.into_owned())
        } else {
            None
        }
    })
}

fn billing_token_cookie(token: &str, secure: bool) -> HeaderValue {
    let secure_attr = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{BILLING_TOKEN_COOKIE}={}; Max-Age={BILLING_TOKEN_COOKIE_TTL_SECS}; Path=/; HttpOnly; SameSite=Lax{secure_attr}"
        ,
        urlencoding::encode(token)
    ))
    .expect("billing token cookie should be valid")
}

fn clear_billing_token_cookie(secure: bool) -> HeaderValue {
    let secure_attr = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{BILLING_TOKEN_COOKIE}=; Max-Age=0; Path=/; HttpOnly; SameSite=Lax{secure_attr}"
    ))
    .expect("billing token clear cookie should be valid")
}

fn attach_billing_cookie(mut response: Response, cookie: HeaderValue) -> Response {
    response.headers_mut().append(header::SET_COOKIE, cookie);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_return_redirects_known_fields() {
        let params = HashMap::from([
            ("token".to_string(), "tok_123".to_string()),
            ("status".to_string(), "success".to_string()),
        ]);

        assert_eq!(
            hosted_return_location(&params),
            "/billing/return?status=success"
        );
    }

    #[test]
    fn hosted_return_falls_back_to_failure_without_payload() {
        assert_eq!(
            hosted_return_location(&HashMap::new()),
            "/billing/return?status=failure"
        );
    }

    #[test]
    fn finalize_request_prefers_body_token_over_cookie() {
        let request = FinalizeCheckoutRequest {
            token: Some("body-token".to_string()),
        };

        assert_eq!(
            read_cookie_token(&request, Some("hiveplane_billing_checkout=cookie-token")),
            Some("body-token".to_string())
        );
    }

    #[test]
    fn finalize_request_reads_billing_token_cookie() {
        let request = FinalizeCheckoutRequest::default();

        assert_eq!(
            read_cookie_token(
                &request,
                Some("foo=bar; hiveplane_billing_checkout=tok_123%2Fabc; baz=qux")
            ),
            Some("tok_123/abc".to_string())
        );
    }
}
