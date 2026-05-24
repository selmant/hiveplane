BEGIN;

create sequence desired_resource_revision_seq as BIGINT;

create table desired_resources (
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (
        kind IN ('Agent', 'AgentPool', 'AgentTask', 'AgentWorkflow', 'AgentToolBinding')
    ),
    namespace TEXT NOT NULL CHECK (char_length(btrim(namespace)) > 0),
    name TEXT NOT NULL CHECK (char_length(btrim(name)) > 0),
    spec_json JSONB NOT NULL CHECK (jsonb_typeof(spec_json) = 'object'),
    desired_revision BIGINT NOT NULL DEFAULT nextval('desired_resource_revision_seq'),
    sync_state TEXT NOT NULL DEFAULT 'pending' CHECK (sync_state IN ('pending', 'applied', 'failed')),
    last_synced_revision BIGINT,
    last_synced_at TIMESTAMPTZ,
    last_sync_error TEXT,
    deleted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (company_id, kind, namespace, name),
    CHECK (last_synced_revision IS NULL OR last_synced_revision <= desired_revision)
);

create index desired_resources_company_active_idx
    on desired_resources (company_id, kind, namespace, name)
    where deleted_at IS NULL;

create index desired_resources_company_revision_idx
    on desired_resources (company_id, desired_revision);

COMMIT;
