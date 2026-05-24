CREATE TABLE pending_task_approvals (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL REFERENCES companies (id),
    cluster_id uuid NOT NULL REFERENCES clusters (cluster_id),
    namespace text NOT NULL,
    name text NOT NULL,
    agent_ref text NOT NULL,
    approvers jsonb NOT NULL DEFAULT '[]',
    timeout text,
    prompt_preview text NOT NULL DEFAULT '',
    requested_at timestamptz NOT NULL,
    reported_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (company_id, cluster_id, namespace, name)
);

CREATE INDEX ON pending_task_approvals (company_id);
CREATE INDEX ON pending_task_approvals (cluster_id);
