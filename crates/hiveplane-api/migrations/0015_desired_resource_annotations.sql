ALTER TABLE desired_resources
ADD COLUMN annotations_json JSONB NOT NULL DEFAULT '{}'::jsonb
CHECK (jsonb_typeof(annotations_json) = 'object');
