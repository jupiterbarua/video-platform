-- Jobs: a job description and the settings for its interview questions.
-- Every row belongs to one company; every query filters by company_id.
CREATE SCHEMA IF NOT EXISTS jobs;

CREATE TABLE jobs.jobs (
    id             UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id     UUID        NOT NULL REFERENCES org.companies (id) ON DELETE CASCADE,
    created_by     UUID        REFERENCES org.recruiters (id) ON DELETE SET NULL,
    title          TEXT        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    description    TEXT        NOT NULL CHECK (char_length(description) BETWEEN 1 AND 20000),
    language       TEXT        NOT NULL,
    seniority      TEXT        NOT NULL CHECK (seniority IN ('junior', 'mid', 'senior', 'lead')),
    question_count INTEGER     NOT NULL CHECK (question_count BETWEEN 1 AND 20),
    status         TEXT        NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'questions_ready')),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The list view: a company's jobs, newest first.
CREATE INDEX jobs_company_created_idx ON jobs.jobs (company_id, created_at DESC);