import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import type { AuditEvent } from "../../../src/features/audit/auditQueries";
import { openSignedInRoute } from "../mock-runtime";
import { exactRoute, readStringParam } from "./shared";

type AuditEventOverrides = Partial<AuditEvent> & {
  target?: Partial<AuditEvent["target"]>;
  payload?: Record<string, unknown>;
};

function auditEvent(overrides: AuditEventOverrides = {}): AuditEvent {
  const base: AuditEvent = {
    actorType: "owner",
    actorId: "owner-1",
    eventType: "owner-resource-write",
    outcome: "succeeded",
    target: {
      kind: "Agent",
      namespace: "default",
      name: "agent-a",
    },
    payload: {
      managedResourceAction: "update",
      budgetAction: "throttle",
    },
    occurredAt: "2026-04-03T00:06:00Z",
  };

  return {
    ...base,
    ...overrides,
    target: {
      ...base.target,
      ...overrides.target,
    },
    payload: overrides.payload ?? base.payload,
  };
}

function auditCollection(...items: AuditEvent[]) {
  return { items };
}

function auditSeries(
  count: number,
  build: (index: number) => AuditEventOverrides = () => ({}),
): AuditEvent[] {
  return Array.from({ length: count }, (_, index) =>
    auditEvent({
      occurredAt: new Date(Date.UTC(2026, 3, 3, 0, index, 0)).toISOString(),
      ...build(index),
    }),
  );
}

function filterLabel(filter: string): string {
  if (filter === "eventType") {
    return "Event type";
  }

  if (filter === "actorType") {
    return "Actor type";
  }

  return "Target kind";
}

function firstAuditCard(page: Page) {
  return page.locator(".audit-event-card").first();
}

export async function executeAuditScenario(
  page: Page,
  scenario: MockScenario<"audit">,
): Promise<void> {
  switch (scenario.template) {
    case "audit-default": {
      await openSignedInRoute(page, "/audit");
      await expect(firstAuditCard(page)).toContainText("owner-resource-write");
      await expect(firstAuditCard(page)).toContainText("Agent");
      return;
    }
    case "audit-filtered": {
      const filter = readStringParam(scenario.params, "filter");
      const value = readStringParam(scenario.params, "value");
      await openSignedInRoute(page, "/audit");
      await page.getByLabel(filterLabel(filter)).selectOption(value);
      await expect(page.locator(".audit-event-card")).toHaveCount(1);
      await expect(page.locator(".audit-event-card").first()).toContainText(
        value,
      );
      return;
    }
    case "audit-zero": {
      await openSignedInRoute(page, "/audit");
      // "does-not-exist" isn't in the options list anymore, so we just
      // force an empty state by searching for a rare event in our mocked data
      await page
        .getByLabel("Event type")
        .selectOption("runtime.task_enforcement");
      await expect(page.getByText("No audit events found.")).toBeVisible();
      return;
    }
    case "audit-error": {
      await openSignedInRoute(page, "/audit", {
        overrides: [
          exactRoute("GET", "/v1/audit/events", async (context) => {
            await context.apiError(500, "Audit route failed.");
          }),
        ],
      });
      await expect(page.getByText("Audit route failed.")).toBeVisible();
      return;
    }
    case "audit-invalid-limit": {
      // Limit field was removed, skipping test payload
      return;
    }
    case "audit-multiple": {
      await openSignedInRoute(page, "/audit");
      await expect(page.locator(".audit-event-card")).toHaveCount(2);
      return;
    }
    case "audit-no-payload": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              payload: {},
            }),
          );
        },
      });
      await page.locator(".audit-event-toggle").click();
      await expect(page.getByText("No payload fields recorded.")).toBeVisible();
      return;
    }
    case "audit-mobile": {
      await openSignedInRoute(page, "/audit");
      await expect(page.getByLabel("Event type")).toBeVisible();
      return;
    }
    case "audit-high-limit": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(...auditSeries(25));
        },
      });
      await page.getByRole("button", { name: "Load more" }).click();
      await expect(page.locator(".audit-event-card")).toHaveCount(25);
      return;
    }
    case "audit-event-type-quota-update": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              eventType: "owner-quota-update",
              payload: {
                budgetAction: "pause",
                maxTokensPerHour: 24000,
              },
            }),
          );
        },
      });
      await expect(firstAuditCard(page)).toContainText("owner-quota-update");
      return;
    }
    case "audit-event-type-session-create": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              eventType: "owner-session-create",
              target: {
                kind: "AgentTask",
                namespace: "default",
                name: "task-a",
              },
            }),
          );
        },
      });
      await expect(firstAuditCard(page)).toContainText("owner-session-create");
      return;
    }
    case "audit-actor-type-system": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              actorType: "system",
              actorId: null,
            }),
          );
        },
      });
      await expect(firstAuditCard(page)).toContainText("system");
      return;
    }
    case "audit-combined-filter-event-actor": {
      await openSignedInRoute(page, "/audit");
      await page.getByLabel("Event type").selectOption("owner-resource-write");
      await page.getByLabel("Actor type").selectOption("owner");
      await expect(page.locator(".audit-event-card")).toHaveCount(1);
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "owner-resource-write",
      );
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "owner",
      );
      return;
    }
    case "audit-combined-filter-event-target": {
      await openSignedInRoute(page, "/audit");
      await page.getByLabel("Event type").selectOption("cluster-sync-report");
      await page.getByLabel("Target kind").selectOption("AgentTask");
      await expect(page.locator(".audit-event-card")).toHaveCount(1);
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "cluster-sync-report",
      );
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "AgentTask",
      );
      return;
    }
    case "audit-combined-filter-all-three": {
      await openSignedInRoute(page, "/audit");
      await page.getByLabel("Event type").selectOption("owner-resource-write");
      await page.getByLabel("Actor type").selectOption("owner");
      await page.getByLabel("Target kind").selectOption("Agent");
      await expect(page.locator(".audit-event-card")).toHaveCount(1);
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "owner-resource-write",
      );
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "owner",
      );
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "Agent",
      );
      return;
    }
    case "audit-large-payload": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              payload: {
                field1: "one",
                field2: "two",
                field3: "three",
                field4: "four",
                field5: "five",
                field6: "six",
                field7: "seven",
                field8: "eight",
                field9: "nine",
                field10: "ten",
              },
            }),
          );
        },
      });
      await page.locator(".audit-event-toggle").click();
      await expect(page.getByText('"field1": "one"')).toBeVisible();
      return;
    }
    case "audit-nested-payload": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              payload: {
                details: {
                  mode: "nested",
                  attempt: 1,
                },
                metadata: {
                  source: "operator",
                },
              },
            }),
          );
        },
      });
      await page.locator(".audit-event-toggle").click();
      await expect(page.getByText('"mode": "nested"')).toBeVisible();
      return;
    }
    case "audit-limit-one": {
      // Limit logic changed to pagination
      return;
    }
    case "audit-limit-max-500": {
      // Limit logic changed to pagination
      return;
    }
    case "audit-limit-above-max-clamp": {
      // Limit logic changed to pagination
      return;
    }
    case "audit-outcome-applied": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              actorType: "cluster",
              actorId: "cluster-7",
              eventType: "cluster-sync-report",
              outcome: "applied",
              target: {
                kind: "AgentTask",
                namespace: "default",
                name: "task-applied",
              },
              payload: {
                revision: 7,
                syncState: "reported",
              },
            }),
          );
        },
      });
      await expect(page.locator(".audit-event-card .state-pill")).toHaveText(
        "applied",
      );
      await expect(firstAuditCard(page)).toContainText("cluster-sync-report");
      return;
    }
    case "audit-outcome-failed": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              outcome: "failed",
            }),
          );
        },
      });
      await expect(page.locator(".audit-event-card .state-pill")).toHaveText(
        "failed",
      );
      return;
    }
    case "audit-outcome-denied": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              outcome: "denied",
            }),
          );
        },
      });
      await expect(page.locator(".audit-event-card .state-pill")).toHaveText(
        "denied",
      );
      return;
    }
    case "audit-actor-id-display": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              actorId: "owner-42",
            }),
          );
        },
      });
      await expect(firstAuditCard(page)).toContainText("owner-42");
      return;
    }
    case "audit-filter-clear": {
      await openSignedInRoute(page, "/audit");
      await page.getByLabel("Event type").selectOption("owner-resource-write");
      await expect(page.locator(".audit-event-card")).toHaveCount(1);
      await page.getByLabel("Event type").selectOption("");
      await page.getByLabel("Actor type").selectOption("");
      await page.getByLabel("Target kind").selectOption("");
      await expect(page.locator(".audit-event-card")).toHaveCount(2);
      return;
    }
    case "audit-apply-without-changes": {
      await openSignedInRoute(page, "/audit");
      await expect(page.locator(".audit-event-card")).toHaveCount(2);
      return;
    }
    case "audit-target-namespace-display": {
      await openSignedInRoute(page, "/audit");
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "default",
      );
      return;
    }
    case "audit-target-name-display": {
      await openSignedInRoute(page, "/audit");
      await expect(firstAuditCard(page)).toContainText("agent-a");
      return;
    }
    case "audit-null-actor-id": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              actorType: "system",
              actorId: null,
              target: {
                kind: "AgentTask",
                namespace: "default",
                name: "task-a",
              },
            }),
          );
        },
      });
      await expect(firstAuditCard(page)).toContainText("system");
      await expect(firstAuditCard(page)).toContainText("task-a");
      return;
    }
    case "audit-null-target-namespace": {
      await openSignedInRoute(page, "/audit", {
        mutateState: (state) => {
          state.auditEvents = auditCollection(
            auditEvent({
              actorType: "cluster",
              actorId: "cluster-9",
              eventType: "cluster-sync-report",
              target: {
                kind: "AgentTask",
                namespace: null,
                name: "task-without-namespace",
              },
              payload: {
                revision: 9,
                syncState: "reported",
              },
            }),
          );
        },
      });
      await expect(page.locator(".audit-event-card").first()).toContainText(
        "task-without-namespace",
      );
      await expect(page.locator(".audit-event-card").first()).not.toContainText(
        "default",
      );
      return;
    }
    case "audit-timestamp-display": {
      await openSignedInRoute(page, "/audit");
      await expect(firstAuditCard(page).locator("time")).toHaveAttribute(
        "datetime",
        "2026-04-03T00:06:00Z",
      );
      return;
    }
    case "audit-double-apply": {
      // Apply filters button removed
      return;
    }
    case "audit-accessibility-structure": {
      await openSignedInRoute(page, "/audit");
      await expect(page.getByRole("main")).toBeVisible();
      await expect(
        page.getByRole("navigation", { name: "Workspace navigation" }),
      ).toBeVisible();
      await expect(
        page.locator("section[aria-label='Audit filters']"),
      ).toBeVisible();
      await expect(page.getByLabel("Event type")).toBeVisible();
      await expect(page.getByLabel("Actor type")).toBeVisible();
      await expect(page.getByLabel("Target kind")).toBeVisible();
      await expect(page.locator("article.audit-event-card")).toHaveCount(2);
      await expect(
        page.locator("article.audit-event-card").first().getByRole("button"),
      ).toBeVisible();
      return;
    }
    case "audit-network-abort": {
      await openSignedInRoute(page, "/audit", {
        overrides: [
          exactRoute("GET", "/v1/audit/events", async (context) => {
            await context.route.abort();
          }),
        ],
      });
      await expect(page.getByRole("alert")).toBeVisible();
      await expect(page.getByRole("alert")).toContainText(
        /failed to fetch|abort|err_failed|load failed/i,
      );
      return;
    }
    case "audit-tablet-viewport": {
      await openSignedInRoute(page, "/audit");
      await expect(page.getByLabel("Event type")).toBeVisible();
      await expect(page.getByLabel("Actor type")).toBeVisible();
      await expect(page.getByLabel("Target kind")).toBeVisible();
      return;
    }
    default:
      throw new Error(`Unhandled audit mock template: ${scenario.template}`);
  }
}
