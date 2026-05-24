BEGIN;

create table clusters (
    cluster_id UUID PRIMARY KEY,
    company_id UUID NOT NULL UNIQUE REFERENCES companies(id) ON DELETE CASCADE,
    cluster_name TEXT NOT NULL CHECK (char_length(btrim(cluster_name)) > 0),
    namespace TEXT NOT NULL CHECK (char_length(btrim(namespace)) > 0),
    helm_release_name TEXT NOT NULL CHECK (char_length(btrim(helm_release_name)) > 0),
    credential_hash TEXT NOT NULL CHECK (char_length(credential_hash) > 0),
    registered_at TIMESTAMPTZ,
    last_heartbeat_at TIMESTAMPTZ,
    kubernetes_version TEXT,
    operator_version TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

COMMIT;
