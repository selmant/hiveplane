BEGIN;

-- Rename deprecated desired-resource kind to current kind.
UPDATE desired_resources
SET kind = 'Agent'
WHERE kind = 'AgentPool';

-- AgentTask spec key rename: agentPoolRef -> agentRef.
UPDATE desired_resources
SET spec_json = jsonb_set(
    spec_json - 'agentPoolRef',
    '{agentRef}',
    spec_json->'agentPoolRef',
    true
)
WHERE kind = 'AgentTask'
  AND spec_json ? 'agentPoolRef'
  AND NOT (spec_json ? 'agentRef');

-- Remove kinds no longer supported by the API surface.
DELETE FROM desired_resources
WHERE kind IN ('AgentWorkflow', 'AgentToolBinding');

ALTER TABLE desired_resources
    DROP CONSTRAINT IF EXISTS desired_resources_kind_check;

ALTER TABLE desired_resources
    ADD CONSTRAINT desired_resources_kind_check
    CHECK (kind IN ('Agent', 'AgentTask'));

COMMIT;
