import { expect, test } from "@playwright/test";

import { installWorkspaceApiMock, signInWithUi } from "./helpers";

test.describe("authentication and dashboard", () => {
  test("signs in, keeps the session on refresh, and loads the dashboard", async ({
    page,
  }) => {
    const state = await installWorkspaceApiMock(page);

    await page.goto("/login");
    await expect(
      page.getByRole("heading", {
        name: "Sign in to your company control plane.",
      }),
    ).toBeVisible();

    await signInWithUi(page);
    await expect(page).toHaveURL(/\/dashboard$/);
    await expect(
      page.getByRole("heading", { name: "Control plane dashboard" }),
    ).toBeVisible();
    await expect(page.getByText("Acme Control")).toBeVisible();
    await expect(page.getByText("kind-dev")).toBeVisible();
    await expect(page.getByRole("heading", { name: "task-a" })).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "owner-resource-write" }),
    ).toBeVisible();

    await page.reload();
    await expect(page).toHaveURL(/\/dashboard$/);
    await expect(
      page.getByRole("heading", { name: "Control plane dashboard" }),
    ).toBeVisible();
    await expect(page.getByText(state.session.email)).toBeVisible();

    await page.setViewportSize({ width: 390, height: 844 });
    await expect(
      page.getByRole("navigation", { name: "Workspace navigation" }),
    ).toBeVisible();
    await expect(page.getByRole("button", { name: "Resources" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Sign out" })).toBeVisible();

    await page.getByRole("button", { name: "Sign out" }).click();
    await expect(page).toHaveURL(/\/login$/);
    await expect(
      page.getByRole("heading", {
        name: "Sign in to your company control plane.",
      }),
    ).toBeVisible();
  });

  test("shows validation errors on the sign-in form", async ({ page }) => {
    await installWorkspaceApiMock(page);

    await page.goto("/login");
    await page.getByRole("button", { name: "Sign in" }).click();
    await expect(page.getByRole("alert")).toHaveText(
      "Enter a valid email address.",
    );
  });

  test("renders operator-reported RBAC cluster fields when present", async ({
    page,
  }) => {
    await installWorkspaceApiMock(page, {
      mutateState: (state) => {
        state.cluster.rbac_health = "warn";
        state.cluster.rbac_reported_at = "2026-04-03T00:08:00Z";
        state.cluster.rbac_blocked_checks = 1;
        state.cluster.rbac_warn_checks = 2;
      },
    });

    await page.goto("/login");
    await signInWithUi(page);

    await expect(page.getByText("RBAC audit")).toBeVisible();
    await expect(page.getByText("RBAC warnings")).toBeVisible();
    await expect(page.getByText("Blocked checks")).toBeVisible();
    await expect(page.getByText("Warning checks")).toBeVisible();
    await expect(page.getByText("1 blocked")).toBeVisible();
    await expect(page.getByText("2 warnings")).toBeVisible();
    await expect(page.getByText(/Last audit Apr 3, 2026/)).toBeVisible();
  });
});
