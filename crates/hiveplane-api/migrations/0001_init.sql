BEGIN;

create table companies (
    id UUID PRIMARY KEY,
    display_name TEXT NOT NULL CHECK (char_length(btrim(display_name)) > 0),
    slug TEXT NOT NULL UNIQUE CHECK (slug = lower(slug) AND char_length(btrim(slug)) > 0),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

create table users (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    email_normalized TEXT NOT NULL UNIQUE
        CHECK (
            email_normalized = lower(email_normalized)
            AND position('@' IN email_normalized) > 1
        ),
    password_hash TEXT NOT NULL CHECK (char_length(password_hash) > 0),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT users_single_owner_per_company UNIQUE (company_id)
);

COMMIT;
