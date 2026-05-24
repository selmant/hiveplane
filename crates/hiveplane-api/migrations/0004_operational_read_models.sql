BEGIN;

create table quota_snapshots (
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    agent_namespace TEXT NOT NULL CHECK (char_length(btrim(agent_namespace)) > 0),
    agent_name TEXT NOT NULL CHECK (char_length(btrim(agent_name)) > 0),
    budget_config_json JSONB CHECK (budget_config_json IS NULL OR jsonb_typeof(budget_config_json) = 'object'),
    current_tokens BIGINT NOT NULL CHECK (current_tokens >= 0),
    current_cost_usd DOUBLE PRECISION NOT NULL CHECK (current_cost_usd >= 0),
    budget_status TEXT CHECK (budget_status IS NULL OR char_length(btrim(budget_status)) > 0),
    enforcement_action TEXT CHECK (enforcement_action IS NULL OR char_length(btrim(enforcement_action)) > 0),
    enforcement_reason TEXT CHECK (enforcement_reason IS NULL OR char_length(btrim(enforcement_reason)) > 0),
    source_kind TEXT NOT NULL CHECK (char_length(btrim(source_kind)) > 0),
    source_ref TEXT CHECK (source_ref IS NULL OR char_length(btrim(source_ref)) > 0),
    captured_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (company_id, agent_namespace, agent_name)
);

create index quota_snapshots_company_captured_idx
    on quota_snapshots (company_id, captured_at DESC);

create table task_execution_summaries (
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    task_namespace TEXT NOT NULL CHECK (char_length(btrim(task_namespace)) > 0),
    agent_name TEXT NOT NULL CHECK (char_length(btrim(agent_name)) > 0),
    task_name TEXT NOT NULL CHECK (char_length(btrim(task_name)) > 0),
    history_ref TEXT NOT NULL CHECK (char_length(btrim(history_ref)) > 0),
    attempt INTEGER NOT NULL CHECK (attempt > 0),
    last_run_cost_usd DOUBLE PRECISION CHECK (last_run_cost_usd IS NULL OR last_run_cost_usd >= 0),
    last_run_duration_secs DOUBLE PRECISION CHECK (last_run_duration_secs IS NULL OR last_run_duration_secs >= 0),
    run_count INTEGER NOT NULL DEFAULT 0 CHECK (run_count >= 0),
    recovery_mode TEXT CHECK (recovery_mode IS NULL OR char_length(btrim(recovery_mode)) > 0),
    recovery_summary TEXT CHECK (recovery_summary IS NULL OR char_length(btrim(recovery_summary)) > 0),
    budget_tokens_used BIGINT CHECK (budget_tokens_used IS NULL OR budget_tokens_used >= 0),
    budget_cost_used_usd DOUBLE PRECISION CHECK (budget_cost_used_usd IS NULL OR budget_cost_used_usd >= 0),
    budget_action TEXT CHECK (budget_action IS NULL OR char_length(btrim(budget_action)) > 0),
    summary_timestamp TIMESTAMPTZ NOT NULL,
    captured_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (company_id, history_ref)
);

create index task_execution_summaries_company_summary_idx
    on task_execution_summaries (company_id, summary_timestamp DESC);

create index task_execution_summaries_company_task_idx
    on task_execution_summaries (company_id, task_namespace, task_name, summary_timestamp DESC);

create table audit_events (
    id BIGSERIAL PRIMARY KEY,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    actor_type TEXT NOT NULL CHECK (char_length(btrim(actor_type)) > 0),
    actor_id TEXT CHECK (actor_id IS NULL OR char_length(btrim(actor_id)) > 0),
    event_type TEXT NOT NULL CHECK (char_length(btrim(event_type)) > 0),
    outcome TEXT NOT NULL CHECK (char_length(btrim(outcome)) > 0),
    target_kind TEXT NOT NULL CHECK (char_length(btrim(target_kind)) > 0),
    target_namespace TEXT CHECK (target_namespace IS NULL OR char_length(btrim(target_namespace)) > 0),
    target_name TEXT CHECK (target_name IS NULL OR char_length(btrim(target_name)) > 0),
    payload_json JSONB NOT NULL CHECK (jsonb_typeof(payload_json) = 'object'),
    occurred_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);

create index audit_events_company_occurred_idx
    on audit_events (company_id, occurred_at DESC);

create index audit_events_company_target_idx
    on audit_events (company_id, target_kind, occurred_at DESC);

COMMIT;
