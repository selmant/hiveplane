ALTER TABLE companies ADD COLUMN stripe_customer_id TEXT NULL;
CREATE UNIQUE INDEX companies_stripe_customer_id_key
    ON companies (stripe_customer_id) WHERE stripe_customer_id IS NOT NULL;

CREATE TABLE billing_subscriptions (
    subscription_id      TEXT PRIMARY KEY,
    company_id           UUID NOT NULL UNIQUE REFERENCES companies(id) ON DELETE CASCADE,
    status               TEXT NOT NULL,
    base_price_id        TEXT NOT NULL,
    metered_price_id     TEXT NULL,
    current_period_start TIMESTAMPTZ NULL,
    current_period_end   TIMESTAMPTZ NULL,
    cancel_at_period_end BOOLEAN NOT NULL DEFAULT FALSE,
    past_due_since       TIMESTAMPTZ NULL,
    raw_event_payload    JSONB NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX billing_subscriptions_status_idx ON billing_subscriptions (status);

CREATE TABLE billing_webhook_events (
    event_id     TEXT PRIMARY KEY,
    event_type   TEXT NOT NULL,
    received_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ NULL,
    payload      JSONB NOT NULL
);

CREATE TABLE billing_meter_cursor (
    company_id             UUID PRIMARY KEY REFERENCES companies(id) ON DELETE CASCADE,
    last_reported_tokens   BIGINT NOT NULL DEFAULT 0,
    last_reported_cost_usd NUMERIC(20,6) NOT NULL DEFAULT 0,
    last_reported_at       TIMESTAMPTZ NULL
);
