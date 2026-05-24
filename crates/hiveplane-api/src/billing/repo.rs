use serde_json::Value;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BillingCheckoutSessionRecord {
    pub token: String,
    pub company_id: Uuid,
    pub plan_id: String,
    pub conversation_id: String,
}

pub async fn set_billing_customer_ref(
    pool: &PgPool,
    company_id: Uuid,
    customer_ref: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE companies SET billing_customer_ref = $1, updated_at = $2 WHERE id = $3")
        .bind(customer_ref)
        .bind(OffsetDateTime::now_utc())
        .bind(company_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn create_checkout_session(
    pool: &PgPool,
    company_id: Uuid,
    plan_id: &str,
    token: &str,
    conversation_id: &str,
    payment_page_url: &str,
    initialize_payload: &Value,
) -> sqlx::Result<()> {
    let now = OffsetDateTime::now_utc();
    sqlx::query(
        r#"
        INSERT INTO billing_checkout_sessions (
            token,
            company_id,
            plan_id,
            status,
            conversation_id,
            payment_page_url,
            raw_initialize_payload,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, 'initialized', $4, $5, $6, $7, $7)
        ON CONFLICT (token)
        DO UPDATE SET
            company_id = EXCLUDED.company_id,
            plan_id = EXCLUDED.plan_id,
            status = EXCLUDED.status,
            conversation_id = EXCLUDED.conversation_id,
            payment_page_url = EXCLUDED.payment_page_url,
            raw_initialize_payload = EXCLUDED.raw_initialize_payload,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(token)
    .bind(company_id)
    .bind(plan_id)
    .bind(conversation_id)
    .bind(payment_page_url)
    .bind(initialize_payload)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn checkout_session_by_token(
    pool: &PgPool,
    token: &str,
) -> sqlx::Result<Option<BillingCheckoutSessionRecord>> {
    let row = sqlx::query(
        r#"
        SELECT token, company_id, plan_id, conversation_id
        FROM billing_checkout_sessions
        WHERE token = $1
        "#,
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|row| BillingCheckoutSessionRecord {
        token: row.get("token"),
        company_id: row.get("company_id"),
        plan_id: row.get("plan_id"),
        conversation_id: row.get("conversation_id"),
    }))
}

pub async fn mark_checkout_session_result(
    pool: &PgPool,
    token: &str,
    status: &str,
    provider_reference: Option<&str>,
    finalize_payload: &Value,
) -> sqlx::Result<()> {
    let now = OffsetDateTime::now_utc();
    sqlx::query(
        r#"
        UPDATE billing_checkout_sessions
        SET
            status = $2,
            provider_reference = $3,
            raw_finalize_payload = $4,
            completed_at = CASE WHEN $2 = 'active' THEN $5 ELSE completed_at END,
            updated_at = $5
        WHERE token = $1
        "#,
    )
    .bind(token)
    .bind(status)
    .bind(provider_reference)
    .bind(finalize_payload)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}
