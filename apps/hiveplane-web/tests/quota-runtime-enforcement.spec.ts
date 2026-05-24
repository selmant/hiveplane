import { expect, test } from "@playwright/test";

import {
  installWorkspaceApiMock,
  quotaViewFixture,
  signInWithUi,
} from "./helpers";

test.describe("quota runtime enforcement states", () => {
  test("shows exceeded pause state with live metering totals", async ({
    page,
  }) => {
    await installWorkspaceApiMock(page, {
      mutateState: (state) => {
        state.quotaViews.set(
          "default/agent-a",
          quotaViewFixture("default", "agent-a", {
            budget: {
              maxTokensPerHour: 1,
              maxCostPerDay: "1",
              action: "pause",
              allowedModels: ["gpt-5"],
            },
            runtime: {
              currentTokens: 19000,
              currentCostUsd: 31.25,
              budgetStatus: "exceeded",
              enforcementAction: "pause",
              enforcementReason:
                "budget exceeded: token limit 1 tokens/hour exceeded (current: 19000)",
              sourceKind: "Agent",
              sourceRef: "default/agent-a",
              capturedAt: "2026-04-03T00:05:00Z",
            },
          }),
        );
      },
    });

    await page.goto("/login");
    await signInWithUi(page);

    await page.goto("/quotas?namespace=default&name=agent-a");
    await expect(
      page.getByRole("heading", { name: "default/agent-a" }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "Over budget" }),
    ).toBeVisible();
    await expect(page.getByText("Enforcement pause.")).toBeVisible();
    await expect(page.getByText("19,000")).toBeVisible();
    await expect(page.getByText("$31.25", { exact: true })).toBeVisible();
    await expect(
      page.getByText(/token limit 1 tokens\/hour exceeded/i),
    ).toBeVisible();
  });

  test("shows exceeded alert state while budget action remains alert", async ({
    page,
  }) => {
    await installWorkspaceApiMock(page, {
      mutateState: (state) => {
        state.quotaViews.set(
          "default/agent-a",
          quotaViewFixture("default", "agent-a", {
            budget: {
              maxTokensPerHour: 1,
              maxCostPerDay: "1",
              action: "alert",
              allowedModels: ["gpt-5"],
            },
            runtime: {
              currentTokens: 16000,
              currentCostUsd: 24.01,
              budgetStatus: "exceeded",
              enforcementAction: "alert",
              enforcementReason:
                "budget exceeded but action=alert, request allowed",
              sourceKind: "Agent",
              sourceRef: "default/agent-a",
              capturedAt: "2026-04-03T00:05:00Z",
            },
          }),
        );
      },
    });

    await page.goto("/login");
    await signInWithUi(page);

    await page.goto("/quotas?namespace=default&name=agent-a");
    await expect(
      page.getByRole("heading", { name: "default/agent-a" }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "Over budget" }),
    ).toBeVisible();
    await expect(page.getByText("Enforcement alert.")).toBeVisible();
    await expect(page.getByText("16,000")).toBeVisible();
    await expect(page.getByText("$24.01", { exact: true })).toBeVisible();
    await expect(page.locator('select[name="action"]').last()).toHaveValue(
      "alert",
    );
  });
});
