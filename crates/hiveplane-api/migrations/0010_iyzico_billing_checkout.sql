ALTER TABLE companies RENAME COLUMN stripe_customer_id TO billing_customer_ref;
ALTER INDEX IF EXISTS companies_stripe_customer_id_key
    RENAME TO companies_billing_customer_ref_key;

CREATE TABLE billing_checkout_sessions (
    token                  TEXT PRIMARY KEY,
    company_id             UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    plan_id                TEXT NOT NULL,
    status                 TEXT NOT NULL,
    conversation_id        TEXT NOT NULL,
    payment_page_url       TEXT NOT NULL,
    provider_reference     TEXT NULL,
    raw_initialize_payload JSONB NOT NULL,
    raw_finalize_payload   JSONB NULL,
    completed_at           TIMESTAMPTZ NULL,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX billing_checkout_sessions_company_status_idx
    ON billing_checkout_sessions (company_id, status);
