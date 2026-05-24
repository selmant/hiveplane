import { expect, test } from "@playwright/test";

import { allScenarios, type DemoScenario } from "../catalog/scenarios.mjs";
import { buildScenarioTitle } from "../runtime/mock-runtime";
import {
  executeDemoScenario,
  seedDemoGraph,
  signIntoDemo,
  type DemoSeed,
} from "../runtime/demo-runtime";

const scenarios = allScenarios.filter(
  (scenario): scenario is DemoScenario => scenario.project === "demo-chromium",
);

if (process.env.HIVEPLANE_DEMO_E2E === "1") {
  test.describe.serial("hosted demo scenario catalog", () => {
    let seeded: DemoSeed;

    test.beforeAll(async ({ browser }) => {
      const page = await browser.newPage();
      await signIntoDemo(page);
      seeded = await seedDemoGraph(page);
      await page.close();
    });

    for (const scenario of scenarios) {
      test(`@${scenario.tier} ${scenario.id} ${scenario.title}`, async ({
        page,
      }, testInfo) => {
        expect(testInfo.title).toBe(buildScenarioTitle(scenario));
        await executeDemoScenario(page, scenario, seeded);
      });
    }
  });
}
