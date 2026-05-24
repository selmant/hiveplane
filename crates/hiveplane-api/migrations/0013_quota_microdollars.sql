ALTER TABLE quota_snapshots
    ADD COLUMN current_cost_microdollars BIGINT NOT NULL DEFAULT 0
    CHECK (current_cost_microdollars >= 0);

UPDATE quota_snapshots
SET current_cost_microdollars = ROUND(current_cost_usd * 1000000)::BIGINT;

ALTER TABLE company_quota_policies
    ADD COLUMN current_cost_microdollars BIGINT NOT NULL DEFAULT 0
    CHECK (current_cost_microdollars >= 0);

UPDATE company_quota_policies
SET current_cost_microdollars = ROUND(current_cost_usd * 1000000)::BIGINT;
