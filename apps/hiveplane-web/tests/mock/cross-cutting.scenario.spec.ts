import { expect, test } from "@playwright/test";

import { allScenarios, type MockScenario } from "../catalog/scenarios.mjs";
import { buildScenarioTitle } from "../runtime/mock-runtime";
import { executeMockScenario } from "../runtime/mock-scenarios";

const scenarios = allScenarios.filter(
  (scenario): scenario is MockScenario<"cross-cutting"> =>
    scenario.project === "mocked-chromium" &&
    scenario.domain === "cross-cutting",
);

test.describe("cross-cutting scenario catalog", () => {
  for (const scenario of scenarios) {
    test(`@${scenario.tier} ${scenario.id} ${scenario.title}`, async ({
      page,
    }, testInfo) => {
      expect(testInfo.title).toBe(buildScenarioTitle(scenario));
      await executeMockScenario(page, scenario);
    });
  }
});
