import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import { expectShellNavigation, openSignedInRoute } from "../mock-runtime";
import {
  existingResourceName,
  readManagedResourceKindParam,
  readStringParam,
} from "./shared";

function escapeRegex(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function urlMatcher(route: string): RegExp {
  return new RegExp(`${escapeRegex(route)}$`);
}

function shellNavButton(page: Page, label: string) {
  return page
    .getByRole("navigation", { name: "Workspace navigation" })
    .getByRole("button", {
      name: new RegExp(`^${escapeRegex(label)}\\b`, "i"),
    });
}

async function expectShellEntryActive(
  page: Page,
  label: string,
): Promise<void> {
  const button = shellNavButton(page, label);
  if ((await button.count()) === 0) {
    return;
  }

  await expect(shellNavButton(page, label)).toHaveAttribute(
    "aria-current",
    "page",
  );
}

export async function executeCrossCuttingScenario(
  page: Page,
  scenario: MockScenario<"cross-cutting">,
): Promise<void> {
  switch (scenario.template) {
    case "cross-manifest-missing-identity": {
      await openSignedInRoute(page, "/manifests");
      await expect(
        page.getByText("Select a resource to preview."),
      ).toBeVisible();
      return;
    }
    case "cross-resource-create-deep-link": {
      readManagedResourceKindParam(scenario.params, "kind");
      await openSignedInRoute(page, scenario.route);
      await expect(page).toHaveURL(urlMatcher(scenario.route));
      await expect(page.getByRole("main")).toBeVisible();
      await expectShellNavigation(page);
      return;
    }
    case "cross-resource-edit-deep-link": {
      readManagedResourceKindParam(scenario.params, "kind");
      await openSignedInRoute(page, scenario.route);
      await expect(page).toHaveURL(urlMatcher(scenario.route));
      await expect(page.getByRole("main")).toBeVisible();
      await expectShellNavigation(page);
      return;
    }
    case "cross-resource-manifest-deep-link": {
      const kind = readManagedResourceKindParam(scenario.params, "kind");
      await openSignedInRoute(page, scenario.route);
      await expect(
        page.getByRole("heading", {
          name: `${kind} default/${existingResourceName(kind)}`,
        }),
      ).toBeVisible();
      await expectShellNavigation(page);
      return;
    }
    case "cross-shell-route-active": {
      await openSignedInRoute(page, readStringParam(scenario.params, "route"));
      await expectShellNavigation(page);
      await expectShellEntryActive(
        page,
        readStringParam(scenario.params, "navLabel"),
      );
      await expect(page.getByRole("main")).toBeVisible();
      return;
    }
    case "cross-shell-route-refresh": {
      const route = readStringParam(scenario.params, "route");
      const navLabel = readStringParam(scenario.params, "navLabel");
      await openSignedInRoute(page, route);
      await page.reload();
      await expect(page).toHaveURL(urlMatcher(route));
      await expectShellNavigation(page);
      await expectShellEntryActive(page, navLabel);
      await expect(page.getByRole("main")).toBeVisible();
      return;
    }
    case "cross-shell-route-back": {
      const targetRoute = readStringParam(scenario.params, "route");
      const targetNav = readStringParam(scenario.params, "navLabel");
      await openSignedInRoute(page, "/");
      if ((await shellNavButton(page, targetNav).count()) > 0) {
        await shellNavButton(page, targetNav).click();
      } else {
        await page.goto(targetRoute);
      }
      await expect(page).toHaveURL(urlMatcher(targetRoute));
      await expectShellEntryActive(page, targetNav);
      await page.goBack();
      await expect(page).toHaveURL(urlMatcher("/"));
      await expectShellEntryActive(page, "Dashboard");
      await expect(page.getByRole("main")).toBeVisible();
      return;
    }
    case "cross-session-email-visible": {
      await openSignedInRoute(page, readStringParam(scenario.params, "route"));
      await expectShellNavigation(page);
      await expect(page.getByText("owner@example.com")).toBeVisible();
      await expectShellEntryActive(
        page,
        readStringParam(scenario.params, "navLabel"),
      );
      return;
    }
    case "cross-route-extra-query": {
      const route = readStringParam(scenario.params, "route");
      const detailText = scenario.params.detailText;
      await openSignedInRoute(page, route);
      await expect(page.getByRole("main")).toBeVisible();
      if (typeof detailText === "string") {
        await expect(page.getByText(detailText)).toBeVisible();
      }
      return;
    }
    case "cross-back-forward-manifest": {
      await openSignedInRoute(page, "/resources?kind=AgentTask&mode=create");
      await page.goto(
        "/manifests?kind=AgentTask&namespace=default&name=task-history&source=draft",
      );
      await expect(page).toHaveURL(
        urlMatcher(
          "/manifests?kind=AgentTask&namespace=default&name=task-history&source=draft",
        ),
      );
      await page.goBack();
      await expect(page).toHaveURL(
        urlMatcher("/resources?kind=AgentTask&mode=create"),
      );
      await page.goForward();
      await expect(page).toHaveURL(
        urlMatcher(
          "/manifests?kind=AgentTask&namespace=default&name=task-history&source=draft",
        ),
      );
      return;
    }
    case "cross-nav-major-routes": {
      await openSignedInRoute(page, "/");
      for (const [label, matcher] of [
        ["Resources", /\/resources$/],
        ["Bootstrap", /\/bootstrap$/],
        ["Quotas", /\/quotas$/],
        ["LLM", /\/llm$/],
        ["Audit", /\/audit$/],
      ] as const) {
        await shellNavButton(page, label).click();
        await expect(page).toHaveURL(matcher);
      }
      return;
    }
    case "cross-manifest-return": {
      await openSignedInRoute(page, scenario.route);
      await page.getByRole("button", { name: "Return to workspace" }).click();
      await expect(page).toHaveURL(
        /\/resources\?kind=AgentTask&mode=edit&namespace=default&name=task-a/,
      );
      return;
    }
    case "cross-resource-index-preview": {
      await openSignedInRoute(page, "/resources");
      await page.getByRole("button", { name: "Preview manifest" }).click();
      await expect(page).toHaveURL(/\/manifests\?kind=Agent/);
      return;
    }
    case "cross-dashboard-to-audit": {
      await openSignedInRoute(page, "/");
      await shellNavButton(page, "Audit").click();
      await expect(page).toHaveURL(/\/audit$/);
      return;
    }
    default: {
      throw new Error(
        `Unhandled cross-cutting mock scenario template: ${scenario.template}`,
      );
    }
  }
}
