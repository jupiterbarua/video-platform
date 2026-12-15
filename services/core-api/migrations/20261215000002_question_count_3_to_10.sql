-- Interviews have 3 to 10 questions (was 1 to 20).

-- Existing jobs outside the new range are moved to its nearest edge first;
-- otherwise adding the stricter constraint would fail.
UPDATE jobs.jobs SET question_count = LEAST(GREATEST(question_count, 3), 10)
WHERE question_count NOT BETWEEN 3 AND 10;

ALTER TABLE jobs.jobs DROP CONSTRAINT jobs_question_count_check;
ALTER TABLE jobs.jobs ADD CONSTRAINT jobs_question_count_check
    CHECK (question_count BETWEEN 3 AND 10);