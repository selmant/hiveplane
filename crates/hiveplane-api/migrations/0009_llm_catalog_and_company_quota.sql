ALTER TABLE task_decisions
    ALTER COLUMN actor_user_id DROP NOT NULL;

CREATE TABLE llm_secret_refs (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    provider TEXT NOT NULL,
    namespace TEXT NOT NULL,
    secret_name TEXT NOT NULL,
    description TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_id, name),
    UNIQUE (company_id, namespace, secret_name)
);

CREATE INDEX llm_secret_refs_company_provider_idx
    ON llm_secret_refs (company_id, provider, name);

CREATE TABLE model_profiles (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    provider TEXT NOT NULL,
    model_name TEXT NOT NULL,
    default_secret_ref TEXT NULL,
    description TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_id, name)
);

CREATE TABLE company_quota_policies (
    company_id UUID PRIMARY KEY REFERENCES companies(id) ON DELETE CASCADE,
    budget_config_json JSONB NULL,
    current_tokens BIGINT NOT NULL DEFAULT 0,
    current_cost_usd NUMERIC(20,6) NOT NULL DEFAULT 0,
    budget_status TEXT NULL,
    enforcement_action TEXT NULL,
    enforcement_reason TEXT NULL,
    captured_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE company_quota_paused_agents (
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    namespace TEXT NOT NULL,
    agent_name TEXT NOT NULL,
    paused_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (company_id, namespace, agent_name)
);

CREATE INDEX company_quota_paused_agents_company_idx
    ON company_quota_paused_agents (company_id, paused_at DESC);
