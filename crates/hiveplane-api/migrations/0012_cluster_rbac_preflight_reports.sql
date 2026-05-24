BEGIN;

create table cluster_rbac_preflight_reports (
    cluster_id UUID PRIMARY KEY REFERENCES clusters(cluster_id) ON DELETE CASCADE,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    report_json JSONB NOT NULL CHECK (jsonb_typeof(report_json) = 'object'),
    reported_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

create index cluster_rbac_preflight_reports_company_reported_idx
    on cluster_rbac_preflight_reports (company_id, reported_at DESC);

COMMIT;
