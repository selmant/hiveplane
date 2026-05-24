import { type Page } from "@playwright/test";
import type { MockScenario } from "../catalog/scenarios.mjs";

import { applyScenarioViewport } from "./mock-runtime";
import { executeAuthScenario } from "./executors/auth";
import { executeAuditScenario } from "./executors/audit";
import { executeBootstrapScenario } from "./executors/bootstrap";
import { executeCrossCuttingScenario } from "./executors/cross-cutting";
import { executeDashboardScenario } from "./executors/dashboard";
import { executeHistoryScenario } from "./executors/history";
import { executeQuotaScenario } from "./executors/quotas";
import { executeResourceScenario } from "./executors/resources";

export async function executeMockScenario(
  page: Page,
  scenario: MockScenario,
): Promise<void> {
  await applyScenarioViewport(page, scenario.viewport);

  if (scenario.domain === "auth") {
    await executeAuthScenario(page, scenario);
    return;
  }

  if (scenario.domain === "dashboard") {
    await executeDashboardScenario(page, scenario);
    return;
  }

  if (scenario.domain === "bootstrap") {
    await executeBootstrapScenario(page, scenario);
    return;
  }

  if (scenario.domain === "resources") {
    await executeResourceScenario(page, scenario);
    return;
  }

  if (scenario.domain === "quotas") {
    await executeQuotaScenario(page, scenario);
    return;
  }

  if (scenario.domain === "history") {
    await executeHistoryScenario(page, scenario);
    return;
  }

  if (scenario.domain === "audit") {
    await executeAuditScenario(page, scenario);
    return;
  }

  if (scenario.domain === "cross-cutting") {
    await executeCrossCuttingScenario(page, scenario);
    return;
  }

  throw new Error("Unhandled mock scenario domain.");
}
