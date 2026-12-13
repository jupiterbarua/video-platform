-- Recruiters belong to exactly one company. Login lives in Cognito; this table
-- holds the business data and links to the Cognito user through cognito_sub.
CREATE TABLE org.recruiters (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id  UUID        NOT NULL REFERENCES org.companies (id) ON DELETE CASCADE,
    cognito_sub TEXT        UNIQUE,
    email       TEXT        NOT NULL,
    name        TEXT        NOT NULL,
    role        TEXT        NOT NULL CHECK (role IN ('admin', 'member')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One account per email address, whatever the capitalisation.
CREATE UNIQUE INDEX recruiters_email_key ON org.recruiters (lower(email));
CREATE INDEX recruiters_company_id_idx ON org.recruiters (company_id);

-- Invite-only signup. Only the SHA-256 hash of a code is stored, like a password.
-- A code either creates a new company (company_name) or joins an existing one (company_id).
CREATE TABLE org.invite_codes (
    code_hash    TEXT        PRIMARY KEY,
    company_name TEXT,
    company_id   UUID        REFERENCES org.companies (id) ON DELETE CASCADE,
    role         TEXT        NOT NULL CHECK (role IN ('admin', 'member')),
    expires_at   TIMESTAMPTZ NOT NULL,
    used_at      TIMESTAMPTZ,
    used_by      UUID        REFERENCES org.recruiters (id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((company_name IS NULL) <> (company_id IS NULL))
);