-- AI-generated interview questions per job, and the job's generation status.

-- New statuses: generation runs in the background and can fail.
ALTER TABLE jobs.jobs DROP CONSTRAINT jobs_status_check;
ALTER TABLE jobs.jobs ADD CONSTRAINT jobs_status_check
    CHECK (status IN ('draft', 'generating', 'questions_ready', 'generation_failed'));
-- Why the last generation failed, shown to the recruiter. NULL when it didn't.
ALTER TABLE jobs.jobs ADD COLUMN generation_error TEXT;

CREATE TABLE jobs.questions (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    job_id              UUID        NOT NULL REFERENCES jobs.jobs (id) ON DELETE CASCADE,
    -- Repeated from the job so every query can filter by company directly.
    company_id          UUID        NOT NULL REFERENCES org.companies (id) ON DELETE CASCADE,
    position            INTEGER     NOT NULL CHECK (position >= 1),
    text                TEXT        NOT NULL CHECK (char_length(text) BETWEEN 1 AND 1000),
    question_type       TEXT        NOT NULL
        CHECK (question_type IN ('technical', 'behavioral', 'situational', 'motivational')),
    answer_time_seconds INTEGER     NOT NULL CHECK (answer_time_seconds BETWEEN 30 AND 600),
    good_answer_notes   TEXT        NOT NULL CHECK (char_length(good_answer_notes) BETWEEN 1 AND 2000),
    status              TEXT        NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved')),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (job_id, position)
);