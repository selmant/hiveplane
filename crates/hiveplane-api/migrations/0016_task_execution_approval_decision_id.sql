BEGIN;

ALTER TABLE task_execution_summaries
    ADD COLUMN approval_decision_id UUID;

COMMIT;
