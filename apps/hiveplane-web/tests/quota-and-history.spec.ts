import { expect, test } from "@playwright/test";

import { installWorkspaceApiMock, signInWithUi } from "./helpers";

test.describe("quota, history, and audit views", () => {
  test("updates quota settings and shows history and audit entries", async ({
    page,
  }) => {
    await installWorkspaceApiMock(page);
    const agentBudgetForm = page.locator("form").last();

    await page.goto("/login");
    await signInWithUi(page);

    await page.getByRole("button", { name: "Quotas" }).press("Enter");
    await expect(page).toHaveURL(/\/quotas$/);

    await page.goto("/quotas?namespace=default&name=agent-a");

    await expect(
      page.getByRole("heading", { name: "default/agent-a" }),
    ).toBeVisible();
    await expect(
      page.getByText("Revision-backed quota state for default/agent-a."),
    ).toBeVisible();
    await expect(page.getByText("Runtime tokens")).toBeVisible();

    await agentBudgetForm
      .locator('input[name="maxTokensPerHour"]')
      .fill("24000");
    await agentBudgetForm.locator('input[name="maxCostPerDay"]').fill("150");
    await agentBudgetForm
      .locator('select[name="action"]')
      .selectOption("throttle");
    await agentBudgetForm
      .locator('textarea[name="allowedModels"]')
      .fill("gpt-5, gpt-4.1");
    await agentBudgetForm.getByRole("button", { name: "Save budget" }).click();

    await expect(
      page.getByText("Saved budget for default/agent-a at revision 13."),
    ).toBeVisible();
    await expect(agentBudgetForm.locator('select[name="action"]')).toHaveValue(
      "throttle",
    );

    await page.goto("/history");

    await page.getByLabel("Namespace").fill("default");
    await page.getByLabel("Task name").fill("task-a");
    await page.getByLabel("Limit").fill("1");
    await page.getByRole("button", { name: "Load task history" }).click();

    await expect(
      page.getByRole("heading", { name: /1 summaries/ }),
    ).toBeVisible();
    await expect(page.getByRole("cell", { name: "run-1" })).toBeVisible();
    await expect(
      page
        .locator(".history-entry-card")
        .getByRole("heading", { name: "task-a" }),
    ).toBeVisible();

    await page.goto("/audit");

    await page.getByLabel("Event type").selectOption("owner-resource-write");
    await page.getByLabel("Actor type").selectOption("owner");
    await page.getByLabel("Target kind").selectOption("Agent");

    await expect(
      page.getByRole("button", { name: /owner-resource-write/i }),
    ).toBeVisible();
    await expect(page.getByText("Agent / default / agent-a")).toBeVisible();
  });
});
