BEGIN;

ALTER TABLE clusters
ADD COLUMN bootstrap_credential_hash TEXT CHECK (
    bootstrap_credential_hash IS NULL
    OR char_length(bootstrap_credential_hash) > 0
);

COMMIT;
