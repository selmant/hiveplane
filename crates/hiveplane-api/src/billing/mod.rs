pub(crate) mod client;
pub(crate) mod repo;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{config::BillingConfig, db::postgres::PostgresRepository};

pub const PLAN_LAUNCH: &str = "launch";
pub const PLAN_GROWTH: &str = "growth";
pub const PLAN_SCALE: &str = "scale";

pub(crate) struct LiveBillingService {
    pub(crate) client: client::IyzicoClient,
    pub(crate) db: Arc<PostgresRepository>,
    pub(crate) config: BillingConfig,
}

pub struct BillingService {
    live: Option<LiveBillingService>,
}

#[derive(Debug, Clone)]
pub struct BillingBuyer {
    pub name: String,
    pub surname: String,
    pub email: String,
    pub phone: String,
    pub company_display_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillingCheckoutInit {
    pub token: String,
    pub checkout_url: String,
    pub plan_id: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BillingFinalizeState {
    Success,
    Pending,
    Failure,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillingFinalizeResult {
    pub state: BillingFinalizeState,
    pub plan_id: String,
    pub subscription_status: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct IyzicoCheckoutInitializeResponse {
    status: String,
    token: Option<String>,
    #[serde(rename = "checkoutFormContent")]
    checkout_form_content: Option<String>,
    #[serde(rename = "conversationId")]
    conversation_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct IyzicoCheckoutRetrieveResponse {
    status: String,
    data: Option<IyzicoSubscriptionData>,
}

#[derive(Debug, Deserialize, Serialize)]
struct IyzicoSubscriptionData {
    #[serde(rename = "referenceCode")]
    reference_code: String,
    #[serde(rename = "customerReferenceCode")]
    customer_reference_code: Option<String>,
    #[serde(rename = "subscriptionStatus")]
    subscription_status: Option<String>,
}

impl std::fmt::Debug for BillingService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mode = if self.live.is_some() {
            "live"
        } else {
            "disabled"
        };
        f.debug_struct("BillingService")
            .field("mode", &mode)
            .finish()
    }
}

impl BillingService {
    pub fn new(billing_config: Option<BillingConfig>, db: Arc<PostgresRepository>) -> Self {
        let live = billing_config.map(|config| LiveBillingService {
            client: client::IyzicoClient::new(
                config.iyzico_api_key.clone(),
                config.iyzico_secret_key.clone(),
                config.iyzico_base_url.clone(),
            ),
            db,
            config,
        });
        Self { live }
    }

    pub fn enabled(&self) -> bool {
        self.live.is_some()
    }

    pub async fn initialize_checkout(
        &self,
        company_id: Uuid,
        plan_id: &str,
        buyer: BillingBuyer,
    ) -> anyhow::Result<BillingCheckoutInit> {
        let Some(live) = &self.live else {
            anyhow::bail!("billing is disabled");
        };

        let plan_reference = plan_reference(&live.config, plan_id)
            .ok_or_else(|| anyhow::anyhow!("unknown billing plan"))?;
        let conversation_id = format!("billing-{company_id}-{}", Uuid::new_v4());
        let request_payload = json!({
            "locale": live.config.iyzico_locale,
            "callbackUrl": live.config.iyzico_callback_url,
            "pricingPlanReferenceCode": plan_reference,
            "subscriptionInitialStatus": "ACTIVE",
            "conversationId": conversation_id,
            "customer": {
                "name": buyer.name,
                "surname": buyer.surname,
                "email": buyer.email,
                "gsmNumber": buyer.phone,
                "billingAddress": address_payload(&buyer.company_display_name, &buyer.name, &buyer.surname),
                "shippingAddress": address_payload(&buyer.company_display_name, &buyer.name, &buyer.surname)
            }
        });

        let response: IyzicoCheckoutInitializeResponse = live
            .client
            .post_json("/v2/subscription/checkoutform/initialize", &request_payload)
            .await?;

        if response.status != "success" {
            anyhow::bail!("iyzico checkout initialization failed");
        }

        let token = response
            .token
            .clone()
            .ok_or_else(|| anyhow::anyhow!("iyzico checkout response missing token"))?;
        let checkout_url = payment_page_url(
            live.config.iyzico_base_url.as_str(),
            &token,
            response.checkout_form_content.as_deref(),
        )
        .ok_or_else(|| anyhow::anyhow!("iyzico checkout response missing payment page"))?;

        let payload = serde_json::to_value(&response)?;
        repo::create_checkout_session(
            live.db.agent(),
            company_id,
            plan_id,
            &token,
            response
                .conversation_id
                .as_deref()
                .unwrap_or(conversation_id.as_str()),
            &checkout_url,
            &payload,
        )
        .await?;

        Ok(BillingCheckoutInit {
            token,
            checkout_url,
            plan_id: plan_id.to_string(),
        })
    }

    pub async fn finalize_checkout(
        &self,
        company_id: Uuid,
        token: &str,
    ) -> anyhow::Result<BillingFinalizeResult> {
        let Some(live) = &self.live else {
            anyhow::bail!("billing is disabled");
        };

        let session = repo::checkout_session_by_token(live.db.agent(), token)
            .await?
            .ok_or_else(|| anyhow::anyhow!("checkout session not found"))?;
        if session.company_id != company_id {
            anyhow::bail!("checkout session does not belong to company");
        }

        let response: IyzicoCheckoutRetrieveResponse = live
            .client
            .get(&format!(
                "/v2/subscription/checkoutform/{}?conversationId={}",
                session.token, session.conversation_id
            ))
            .await?;

        let payload = serde_json::to_value(&response)?;
        if response.status != "success" {
            repo::mark_checkout_session_result(live.db.agent(), token, "failed", None, &payload)
                .await?;
            return Ok(BillingFinalizeResult {
                state: BillingFinalizeState::Failure,
                plan_id: session.plan_id,
                subscription_status: None,
            });
        }

        let subscription = response
            .data
            .ok_or_else(|| anyhow::anyhow!("iyzico finalize response missing data"))?;
        let status = subscription
            .subscription_status
            .clone()
            .unwrap_or_else(|| "PENDING".to_string());
        let state = if status.eq_ignore_ascii_case("ACTIVE") {
            BillingFinalizeState::Success
        } else {
            BillingFinalizeState::Pending
        };

        if let Some(customer_reference) = subscription.customer_reference_code.as_deref() {
            repo::set_billing_customer_ref(live.db.agent(), company_id, customer_reference).await?;
        }
        repo::mark_checkout_session_result(
            live.db.agent(),
            token,
            if state == BillingFinalizeState::Success {
                "active"
            } else {
                "pending"
            },
            Some(&subscription.reference_code),
            &payload,
        )
        .await?;

        Ok(BillingFinalizeResult {
            state,
            plan_id: session.plan_id,
            subscription_status: Some(status),
        })
    }
}

fn address_payload(company_display_name: &str, buyer_name: &str, buyer_surname: &str) -> Value {
    json!({
        "address": format!("{company_display_name} billing contact"),
        "zipCode": "00000",
        "contactName": format!("{buyer_name} {buyer_surname}"),
        "city": "Remote",
        "country": "US"
    })
}

fn plan_reference<'a>(config: &'a BillingConfig, plan_id: &str) -> Option<&'a str> {
    match plan_id {
        PLAN_LAUNCH if !config.iyzico_plan_launch.is_empty() => Some(&config.iyzico_plan_launch),
        PLAN_GROWTH if !config.iyzico_plan_growth.is_empty() => Some(&config.iyzico_plan_growth),
        PLAN_SCALE if !config.iyzico_plan_scale.is_empty() => Some(&config.iyzico_plan_scale),
        _ => None,
    }
    .map(String::as_str)
}

fn payment_page_url(
    base_url: &str,
    token: &str,
    checkout_form_content: Option<&str>,
) -> Option<String> {
    if let Some(content) = checkout_form_content
        && let Some(url) = extract_payment_url(content)
    {
        return Some(url);
    }

    let sanitized = base_url.trim_end_matches('/');
    Some(format!("{sanitized}/subscription/checkoutform/{token}"))
}

fn extract_payment_url(content: &str) -> Option<String> {
    let marker = "paymentPageUrl:\"";
    let start = content.find(marker)? + marker.len();
    let rest = &content[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

pub fn split_buyer_name(full_name: &str) -> (String, String) {
    let trimmed = full_name.trim();
    if trimmed.is_empty() {
        return ("Owner".to_string(), "Team".to_string());
    }

    let mut parts = trimmed.split_whitespace();
    let first = parts.next().unwrap_or("Owner").to_string();
    let rest = parts.collect::<Vec<_>>().join(" ");
    if rest.is_empty() {
        (first, "Team".to_string())
    } else {
        (first, rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_name_into_first_and_rest() {
        assert_eq!(
            split_buyer_name("Ada Lovelace"),
            ("Ada".to_string(), "Lovelace".to_string())
        );
        assert_eq!(
            split_buyer_name("Plato"),
            ("Plato".to_string(), "Team".to_string())
        );
    }

    #[test]
    fn derives_payment_page_url_from_embedded_content() {
        let content =
            "var iyziInit = {paymentPageUrl:\"https://sandbox-api.iyzipay.com/pay/abc\"};";
        assert_eq!(
            payment_page_url("https://sandbox-api.iyzipay.com", "abc", Some(content)),
            Some("https://sandbox-api.iyzipay.com/pay/abc".to_string())
        );
    }
}
