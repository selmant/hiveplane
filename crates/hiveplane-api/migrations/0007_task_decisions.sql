CREATE TABLE task_decisions (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL REFERENCES companies (id),
    cluster_id uuid NOT NULL REFERENCES clusters (cluster_id),
    revision bigint NOT NULL,
    kind text NOT NULL,
    namespace text NOT NULL,
    name text NOT NULL,
    action text NOT NULL,
    actor_user_id uuid NOT NULL REFERENCES users (id),
    actor_email text NOT NULL,
    reason text,
    created_at timestamptz NOT NULL DEFAULT now(),
    applied_at timestamptz,
    apply_error text
);

CREATE SEQUENCE task_decisions_revision_seq;
CREATE UNIQUE INDEX ON task_decisions (cluster_id, revision);
CREATE INDEX ON task_decisions (cluster_id, revision) WHERE applied_at IS NULL;
