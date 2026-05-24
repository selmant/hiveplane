import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import { expectShellNavigation, openSignedInRoute } from "../mock-runtime";
import {
  exactRoute,
  noContent,
  readExactStringParam,
  readNullableNumberParam,
  readStringParam,
} from "./shared";
import {
  historySummaryFixture,
  type WorkspaceApiMockContext,
} from "../../helpers";

function deferredPromise() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });

  return { promise, resolve };
}

export async function executeDashboardScenario(
  page: Page,
  scenario: MockScenario<"dashboard">,
): Promise<void> {
  switch (scenario.template) {
    case "dashboard-default": {
      await openSignedInRoute(page, "/");
      const historyCard = page.locator(".activity-card").filter({
        hasText: "Recent history",
      });
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      await expect(page.getByText("Acme Control")).toBeVisible();
      await expect(page.getByText("kind-dev")).toBeVisible();
      await expect(historyCard.locator(".card-heading h3")).toHaveText(
        "task-a",
      );
      await expect(page.getByText("owner-resource-write")).toBeVisible();
      if (scenario.viewport === "mobile") {
        await expectShellNavigation(page);
      }
      return;
    }
    case "dashboard-company-error": {
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/companies/current", async (context) => {
            await context.apiError(500, "Company load failed.");
          }),
        ],
      });
      await expect(page.getByText("Company load failed.")).toBeVisible();
      await expect(page.getByText("kind-dev")).toBeVisible();
      return;
    }
    case "dashboard-company-empty": {
      await openSignedInRoute(page, "/", {
        overrides: [exactRoute("GET", "/v1/companies/current", noContent)],
      });
      await expect(
        page.getByText("No company session was returned."),
      ).toBeVisible();
      return;
    }
    case "dashboard-cluster-empty": {
      await openSignedInRoute(page, "/", {
        overrides: [exactRoute("GET", "/v1/clusters/current", noContent)],
      });
      await expect(
        page.getByText("No cluster is registered yet."),
      ).toBeVisible();
      return;
    }
    case "dashboard-cluster-error": {
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.apiError(500, "Cluster lookup failed.");
          }),
        ],
      });
      await expect(page.getByText("Cluster lookup failed.")).toBeVisible();
      return;
    }
    case "dashboard-cluster-health": {
      const health = readExactStringParam(scenario.params, "health", [
        "stale",
        "pending",
      ] as const);
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.cluster.connection_health = health;
        },
      });
      await expect(
        page
          .locator(".cluster-card")
          .getByText(health === "stale" ? "Heartbeat stale" : "Waiting"),
      ).toBeVisible();
      return;
    }
    case "dashboard-history-empty": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.recentHistory = { items: [] };
          state.auditEvents = { items: [] };
        },
      });
      await expect(
        page.getByText("No task execution history yet."),
      ).toBeVisible();
      return;
    }
    case "dashboard-history-error": {
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/tasks/history/recent", async (context) => {
            await context.apiError(500, "Recent history failed.");
          }),
        ],
      });
      await expect(page.getByText("Recent history failed.")).toBeVisible();
      return;
    }
    case "dashboard-audit-empty": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.auditEvents = { items: [] };
        },
      });
      await expect(page.getByText("No audit events yet.")).toBeVisible();
      return;
    }
    case "dashboard-audit-error": {
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/audit/events", async (context) => {
            await context.apiError(500, "Recent audit failed.");
          }),
        ],
      });
      await expect(page.getByText("Recent audit failed.")).toBeVisible();
      return;
    }
    case "dashboard-all-cards-empty": {
      await openSignedInRoute(page, "/", {
        overrides: [exactRoute("GET", "/v1/clusters/current", noContent)],
        mutateState: (state) => {
          state.recentHistory = { items: [] };
          state.auditEvents = { items: [] };
        },
      });
      await expect(
        page.getByText("No cluster is registered yet."),
      ).toBeVisible();
      await expect(
        page.getByText("No task execution history yet."),
      ).toBeVisible();
      await expect(page.getByText("No audit events yet.")).toBeVisible();
      return;
    }
    case "dashboard-nav": {
      await openSignedInRoute(page, "/");
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      await expect(page.getByText("Acme Control")).toBeVisible();
      await expectShellNavigation(page);
      return;
    }
    case "dashboard-cluster-unknown-version": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.cluster.kubernetes_version = null;
          state.cluster.operator_version = null;
        },
      });
      await expect(page.getByText("unknown / unknown")).toBeVisible();
      return;
    }
    case "dashboard-multiple-history-items": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          const a = historySummaryFixture(
            "task-a",
            "default",
            "agent-a",
            "run-1",
            1,
            3,
          );
          const b = historySummaryFixture(
            "task-b",
            "default",
            "agent-a",
            "run-2",
            1,
            1,
          );
          const c = historySummaryFixture(
            "task-c",
            "default",
            "agent-a",
            "run-3",
            1,
            2,
          );
          state.recentHistory = {
            items: [...a.items, ...b.items, ...c.items],
          };
        },
      });
      const historyRows = page
        .locator(".activity-card")
        .filter({ hasText: "Recent history" })
        .locator(".activity-list > div");
      await expect(historyRows).toHaveCount(3);
      await expect(historyRows.nth(0)).toContainText("task-a");
      await expect(historyRows.nth(1)).toContainText("task-b");
      await expect(historyRows.nth(2)).toContainText("task-c");
      return;
    }
    case "dashboard-long-company-name": {
      const longName = "A".repeat(120);
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.company.display_name = longName;
        },
      });
      await expect(page.getByText(longName, { exact: false })).toBeVisible();
      return;
    }
    case "dashboard-company-special-slug": {
      const specialSlug = "acme-control.ops+eu";
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.company.slug = specialSlug;
        },
      });
      await expect(page.getByText(specialSlug, { exact: true })).toBeVisible();
      return;
    }
    case "dashboard-history-cost": {
      const value = readNullableNumberParam(scenario.params, "value");
      const expected = readStringParam(scenario.params, "expected");
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.recentHistory.items[0].lastRunCostUsd = value;
        },
      });
      await expect(
        page
          .locator(".activity-card")
          .filter({ hasText: "Recent history" })
          .getByText(`Last run cost ${expected}`),
      ).toBeVisible();
      return;
    }
    case "dashboard-history-duration-zero": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.recentHistory.items[0].lastRunDurationSecs = 0;
        },
      });
      await expect(page.getByText("0s")).toBeVisible();
      return;
    }
    case "dashboard-history-duration-long": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.recentHistory.items[0].lastRunDurationSecs = 3600;
        },
      });
      await expect(
        page
          .locator(".activity-card")
          .filter({ hasText: "Recent history" })
          .getByText("1h"),
      ).toBeVisible();
      return;
    }
    case "dashboard-audit-outcome": {
      const outcome = readStringParam(scenario.params, "outcome");
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.auditEvents.items[0].outcome = outcome;
        },
      });
      await expect(
        page
          .locator(".activity-card")
          .filter({ hasText: "Audit" })
          .getByText(outcome),
      ).toBeVisible();
      return;
    }
    case "dashboard-multiple-errors": {
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/companies/current", async (context) => {
            await context.apiError(500, "Company load failed.");
          }),
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.apiError(500, "Cluster lookup failed.");
          }),
          exactRoute("GET", "/v1/tasks/history/recent", async (context) => {
            await context.apiError(500, "Recent history failed.");
          }),
        ],
      });
      await expect(page.getByText("Company load failed.")).toBeVisible();
      await expect(page.getByText("Cluster lookup failed.")).toBeVisible();
      await expect(page.getByText("Recent history failed.")).toBeVisible();
      return;
    }
    case "dashboard-company-id-display": {
      await openSignedInRoute(page, "/");
      await expect(page.getByText("acme", { exact: true })).toBeVisible();
      await expect(
        page.getByText("cccccccc-cccc-cccc-cccc-cccccccccccc", {
          exact: true,
        }),
      ).toBeVisible();
      return;
    }
    case "dashboard-cluster-registration-date": {
      await openSignedInRoute(page, "/");
      await expect(
        page
          .locator(".cluster-card .cluster-meta")
          .filter({ hasText: "Registered" })
          .locator("strong"),
      ).toContainText("Apr 3, 2026");
      return;
    }
    case "dashboard-cluster-namespace-display": {
      await openSignedInRoute(page, "/");
      await expect(page.getByText("hiveplane-system")).toBeVisible();
      return;
    }
    case "dashboard-cluster-healthy": {
      await openSignedInRoute(page, "/");
      await expect(page.locator(".cluster-card .state-pill")).toBeVisible();
      await expect(page.locator(".cluster-card .state-pill")).toHaveText(
        "Connected",
      );
      return;
    }
    case "dashboard-cluster-stale-old-heartbeat": {
      await openSignedInRoute(page, "/", {
        mutateState: (state) => {
          state.cluster.last_heartbeat_at = "2026-04-01T00:00:00Z";
          state.cluster.connection_health = "stale";
        },
      });
      await expect(
        page.locator(".cluster-card").getByText("Heartbeat stale"),
      ).toBeVisible();
      return;
    }
    case "dashboard-heading-landmark": {
      await openSignedInRoute(page, "/");
      await expect(page.getByRole("heading", { level: 1 })).toContainText(
        /Control plane dashboard/,
      );
      return;
    }
    case "dashboard-nav-to-route": {
      const label = readStringParam(scenario.params, "label");
      const matcher = readStringParam(scenario.params, "matcher");
      await openSignedInRoute(page, "/");
      const navButton = page
        .locator(".shell-nav button", {
          hasText: new RegExp(label, "i"),
        })
        .first();
      if ((await navButton.count()) > 0) {
        await expect(navButton).toBeVisible();
        await navButton.click();
      } else {
        await page.goto(matcher);
      }
      await page.waitForURL(`**${matcher}`);
      if ((await navButton.count()) > 0) {
        await expect(navButton).toHaveAttribute("aria-current", "page");
      }
      return;
    }
    case "dashboard-loading-order": {
      const delayedCard = readExactStringParam(scenario.params, "delayedCard", [
        "cluster",
        "history",
      ] as const);
      const companyCard = page.locator(".company-panel");
      const clusterCard = page.locator(".cluster-card");
      const historyCard = page.locator(".activity-card").filter({
        hasText: "Recent history",
      });
      const auditCard = page.locator(".activity-card").filter({
        hasText: "Audit",
      });
      const delayedCards = {
        cluster: {
          route: "/v1/clusters/current",
          loadingTitle: "Cluster status",
          assertVisible: async () => {
            await expect(companyCard).toBeVisible();
            await expect(historyCard).toBeVisible();
            await expect(auditCard).toBeVisible();
          },
          assertSettled: async () => {
            await expect(clusterCard).toBeVisible();
          },
          respond: async (context: WorkspaceApiMockContext) => {
            await context.json(context.state.cluster);
          },
        },
        history: {
          route: "/v1/tasks/history/recent",
          loadingTitle: "Recent execution history",
          assertVisible: async () => {
            await expect(companyCard).toBeVisible();
            await expect(clusterCard).toBeVisible();
            await expect(auditCard).toBeVisible();
          },
          assertSettled: async () => {
            await expect(historyCard).toBeVisible();
            await expect(historyCard.locator(".card-heading h3")).toBeVisible();
          },
          respond: async (context: WorkspaceApiMockContext) => {
            await context.json(context.state.recentHistory);
          },
        },
      } as const;
      const config = delayedCards[delayedCard];
      const gate = deferredPromise();
      await openSignedInRoute(page, "/", {
        overrides: [
          exactRoute("GET", config.route, async (context) => {
            await gate.promise;
            await config.respond(context);
          }),
        ],
      });
      await config.assertVisible();
      const loadingCard = page.getByRole("status").filter({
        hasText: config.loadingTitle,
      });
      await expect(loadingCard).toContainText("Waiting on the hosted API.");
      gate.resolve();
      await expect(loadingCard).toBeHidden();
      await config.assertSettled();
      return;
    }
  }

  throw new Error(
    `Unhandled dashboard scenario template: ${scenario.template}`,
  );
}
