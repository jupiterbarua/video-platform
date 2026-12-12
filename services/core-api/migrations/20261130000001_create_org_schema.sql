-- The Organization module owns its own schema (ADR 0008: one schema per module).
CREATE SCHEMA IF NOT EXISTS org;

CREATE TABLE org.companies (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    name            TEXT        NOT NULL,
    retention_days  INTEGER     NOT NULL DEFAULT 90 CHECK (retention_days > 0),
    ai_monthly_limit INTEGER    NOT NULL DEFAULT 100 CHECK (ai_monthly_limit >= 0),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
