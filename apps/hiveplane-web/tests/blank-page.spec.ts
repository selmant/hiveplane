import { expect, test } from "@playwright/test";

import { installWorkspaceApiMock } from "./helpers";

test("check for console errors on llm page", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") {
      errors.push(msg.text());
    }
  });
  page.on("pageerror", (error) => {
    errors.push(error.message);
  });

  await installWorkspaceApiMock(page, { signedIn: true });
  await page.goto("/llm", { waitUntil: "domcontentloaded" });

  await expect(
    page.getByRole("heading", {
      name: "Fast-track the four common providers.",
    }),
  ).toBeVisible();
  expect(errors).toEqual([]);
});
