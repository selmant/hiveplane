import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import { historySummaryFixture } from "../../helpers";
import { openSignedInRoute } from "../mock-runtime";
import { exactRoute, startsWithRoute } from "./shared";

import type { TaskExecutionSummary } from "../../../src/features/history/historyQueries";

type SummaryOverrides = {
  namespace?: string;
  agentName?: string;
  historyRef?: string;
  attempt?: number;
  runCount?: number;
  lastRunCostUsd?: number | null;
  lastRunDurationSecs?: number | null;
  recoveryMode?: string | null;
  recoveryDetail?: string | null;
  tokensUsed?: number | null;
  budgetCostUsd?: number | null;
  budgetAction?: string | null;
  summaryTimestamp?: string;
  capturedAt?: string;
};

function valueOr<T>(value: T | undefined, fallback: T): T {
  return value === undefined ? fallback : value;
}

function makeSummary(
  taskName: string,
  overrides: SummaryOverrides = {},
): TaskExecutionSummary {
  const base = historySummaryFixture(
    taskName,
    valueOr(overrides.namespace, "default"),
    valueOr(overrides.agentName, "agent-a"),
    valueOr(overrides.historyRef, "run-1"),
    valueOr(overrides.attempt, 1),
    valueOr(overrides.runCount, 3),
  ).items[0];

  return {
    ...base,
    task: {
      ...base.task,
      namespace: valueOr(overrides.namespace, base.task.namespace),
      agentName: valueOr(overrides.agentName, base.task.agentName),
      taskName,
      historyRef: valueOr(overrides.historyRef, base.task.historyRef),
      attempt: valueOr(overrides.attempt, base.task.attempt),
    },
    lastRunCostUsd: valueOr(overrides.lastRunCostUsd, base.lastRunCostUsd),
    lastRunDurationSecs: valueOr(
      overrides.lastRunDurationSecs,
      base.lastRunDurationSecs,
    ),
    runCount: valueOr(overrides.runCount, base.runCount),
    recovery: {
      ...base.recovery,
      mode: valueOr(overrides.recoveryMode, base.recovery.mode),
      detail: valueOr(overrides.recoveryDetail, base.recovery.detail),
    },
    budget: {
      ...base.budget,
      tokensUsed: valueOr(overrides.tokensUsed, base.budget.tokensUsed),
      costUsedUsd: valueOr(overrides.budgetCostUsd, base.budget.costUsedUsd),
      budgetAction: valueOr(overrides.budgetAction, base.budget.budgetAction),
    },
    summaryTimestamp: valueOr(
      overrides.summaryTimestamp,
      base.summaryTimestamp,
    ),
    capturedAt: valueOr(overrides.capturedAt, base.capturedAt),
  };
}

function recentItems(items: TaskExecutionSummary[]): {
  items: TaskExecutionSummary[];
} {
  return { items };
}

async function loadTaskHistory(
  page: Page,
  options: {
    namespace?: string;
    taskName: string;
    limit?: string;
  },
): Promise<void> {
  await page.getByLabel("Namespace").fill(options.namespace ?? "default");
  await page.getByLabel("Task name").fill(options.taskName);

  if (options.limit !== undefined) {
    await page.getByLabel("Limit").fill(options.limit);
  }

  await page.getByRole("button", { name: "Load task history" }).click();
}

export async function executeHistoryScenario(
  page: Page,
  scenario: MockScenario<"history">,
): Promise<void> {
  switch (scenario.template) {
    case "history-recent-default": {
      await openSignedInRoute(page, "/history");
      await expect(
        page.getByRole("heading", { name: /summaries/i }),
      ).toBeVisible();
      await expect(page.getByRole("cell", { name: "run-1" })).toBeVisible();
      return;
    }
    case "history-recent-limit": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            ...state.recentHistory.items,
            makeSummary("task-b", {
              historyRef: "run-2",
              attempt: 2,
              runCount: 4,
              capturedAt: "2026-04-03T00:08:00Z",
            }),
          ];
        },
      });
      await page
        .locator(".history-control-card")
        .first()
        .getByRole("spinbutton")
        .fill("1");
      await expect(
        page.locator(".history-table-card .state-pill"),
      ).toContainText("Limit 1");
      await expect(page.locator(".history-table tbody tr")).toHaveCount(1);
      await expect(page.getByRole("cell", { name: "run-1" })).toBeVisible();
      await expect(page.getByRole("cell", { name: "run-2" })).toHaveCount(0);
      return;
    }
    case "history-recent-empty": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([]);
        },
      });
      await expect(page.getByText("No recent executions yet.")).toBeVisible();
      return;
    }
    case "history-recent-error": {
      await openSignedInRoute(page, "/history", {
        overrides: [
          exactRoute("GET", "/v1/tasks/history/recent", async (context) => {
            await context.apiError(500, "Recent history route failed.");
          }),
        ],
      });
      await expect(page.getByRole("alert")).toContainText(
        "Recent history route failed.",
      );
      return;
    }
    case "history-task-empty": {
      await openSignedInRoute(page, "/history");
      await expect(page.getByText("Choose a task to inspect.")).toBeVisible();
      return;
    }
    case "history-task-success": {
      await openSignedInRoute(page, "/history");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: "task-a" }),
      ).toBeVisible();
      return;
    }
    case "history-task-multi": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.taskHistory.set(
            "default/task-a",
            recentItems([
              makeSummary("task-a", {
                historyRef: "run-1",
                attempt: 1,
                runCount: 3,
              }),
              makeSummary("task-a", {
                historyRef: "run-2",
                attempt: 2,
                runCount: 4,
                capturedAt: "2026-04-03T00:08:00Z",
              }),
            ]),
          );
        },
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toHaveCount(2);
      return;
    }
    case "history-task-zero": {
      await openSignedInRoute(page, "/history");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("ghost-task");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toHaveCount(0);
      return;
    }
    case "history-task-error": {
      await openSignedInRoute(page, "/history", {
        overrides: [
          startsWithRoute(
            "GET",
            "/v1/tasks/default/task-a/history",
            async (context) => {
              await context.apiError(500, "Task history route failed.");
            },
          ),
        ],
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.getByRole("alert")).toContainText(
        "Task history route failed.",
      );
      return;
    }
    case "history-blank-lookup-clears": {
      await openSignedInRoute(page, "/history");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toHaveCount(1);
      await page.getByLabel("Namespace").fill("");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.getByText("Choose a task to inspect.")).toBeVisible();
      return;
    }
    case "history-invalid-limit": {
      let requestedLimit = "";
      await openSignedInRoute(page, "/history", {
        overrides: [
          startsWithRoute(
            "GET",
            "/v1/tasks/default/task-a/history",
            (context) => {
              requestedLimit = context.searchParams.get("limit") ?? "";
            },
          ),
        ],
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByLabel("Limit").fill("0");
      await expect(page.getByLabel("Limit")).toHaveValue("0");
      await page
        .locator("form.history-control-card")
        .evaluate((form: HTMLFormElement) => {
          form.dispatchEvent(
            new Event("submit", { bubbles: true, cancelable: true }),
          );
        });
      await expect.poll(() => requestedLimit).toBe("10");
      return;
    }
    case "history-mobile": {
      await openSignedInRoute(page, "/history");
      await expect(
        page.getByRole("button", { name: "Load task history" }),
      ).toBeVisible();
      return;
    }
    case "history-recent-five-items": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-a", {
              historyRef: "run-1",
              attempt: 1,
              runCount: 1,
            }),
            makeSummary("task-b", {
              historyRef: "run-2",
              attempt: 2,
              runCount: 2,
            }),
            makeSummary("task-c", {
              historyRef: "run-3",
              attempt: 3,
              runCount: 3,
            }),
            makeSummary("task-d", {
              historyRef: "run-4",
              attempt: 4,
              runCount: 4,
            }),
            makeSummary("task-e", {
              historyRef: "run-5",
              attempt: 5,
              runCount: 5,
            }),
          ]);
        },
      });
      await expect(page.locator(".history-table tbody tr")).toHaveCount(5);
      return;
    }
    case "history-recent-one-item": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-a", {
              historyRef: "run-1",
              attempt: 1,
              runCount: 1,
            }),
          ]);
        },
      });
      await expect(page.locator(".history-table tbody tr")).toHaveCount(1);
      await expect(page.getByRole("cell", { name: "run-1" })).toBeVisible();
      return;
    }
    case "history-item-cost-null": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { lastRunCostUsd: null }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText(
        "Not recorded",
      );
      return;
    }
    case "history-item-cost-zero": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { lastRunCostUsd: 0 }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText("$0.00");
      return;
    }
    case "history-item-duration-null": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { lastRunDurationSecs: null }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText(
        "Not recorded",
      );
      return;
    }
    case "history-item-duration-zero": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { lastRunDurationSecs: 0 }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText("0s");
      return;
    }
    case "history-item-duration-long": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { lastRunDurationSecs: 3600 }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText(/60m|1h/);
      return;
    }
    case "history-long-task-name": {
      const longTaskName = `task-${"x".repeat(58)}`;
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary(longTaskName, { historyRef: "run-1" }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText(
        longTaskName,
      );
      return;
    }
    case "history-recovery-mode-fresh-start": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { recoveryMode: "fresh-start" }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText(
        "fresh-start",
      );
      return;
    }
    case "history-recovery-mode-resume": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory.items = [
            makeSummary("task-a", { recoveryMode: "resume" }),
          ];
        },
      });
      await expect(page.locator(".history-table-card")).toContainText("resume");
      return;
    }
    case "history-task-multi-attempts": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.taskHistory.set(
            "default/task-a",
            recentItems([
              makeSummary("task-a", {
                historyRef: "run-5",
                attempt: 5,
                runCount: 7,
              }),
            ]),
          );
        },
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toContainText(
        "Attempt 5",
      );
      return;
    }
    case "history-budget-fields-display": {
      await openSignedInRoute(page, "/history");
      await expect(page.locator(".history-table-card")).toContainText(
        "10 tokens",
      );
      await expect(page.locator(".history-table-card")).toContainText("$1.25");
      await expect(page.locator(".history-table-card")).toContainText("allow");
      return;
    }
    case "history-history-ref-display": {
      await openSignedInRoute(page, "/history");
      await expect(page.getByRole("cell", { name: "run-1" })).toBeVisible();
      return;
    }
    case "history-agent-name-display": {
      await openSignedInRoute(page, "/history");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toContainText(
        "agent-a",
      );
      return;
    }
    case "history-task-switch": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.taskHistory.set(
            "default/task-a",
            recentItems([
              makeSummary("task-a", { historyRef: "run-1", attempt: 1 }),
            ]),
          );
          state.taskHistory.set(
            "default/task-b",
            recentItems([
              makeSummary("task-b", { historyRef: "run-2", attempt: 2 }),
            ]),
          );
        },
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: "task-a" }),
      ).toBeVisible();
      await page.getByLabel("Task name").fill("task-b");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: "task-b" }),
      ).toBeVisible();
      return;
    }
    case "history-recent-and-task-limits-independent": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-a", { historyRef: "run-1", attempt: 1 }),
            makeSummary("task-b", { historyRef: "run-2", attempt: 2 }),
            makeSummary("task-c", { historyRef: "run-3", attempt: 3 }),
          ]);
          state.taskHistory.set(
            "default/task-a",
            recentItems([
              makeSummary("task-a", { historyRef: "run-1", attempt: 1 }),
              makeSummary("task-a", { historyRef: "run-2", attempt: 2 }),
            ]),
          );
        },
      });
      await page
        .locator(".history-control-card")
        .first()
        .getByRole("spinbutton")
        .fill("1");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByLabel("Limit").fill("2");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-table tbody tr")).toHaveCount(1);
      await expect(page.locator(".history-entry-card")).toHaveCount(2);
      return;
    }
    case "history-recent-limit-high": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-a", { historyRef: "run-1", attempt: 1 }),
            makeSummary("task-b", { historyRef: "run-2", attempt: 2 }),
            makeSummary("task-c", { historyRef: "run-3", attempt: 3 }),
            makeSummary("task-d", { historyRef: "run-4", attempt: 4 }),
            makeSummary("task-e", { historyRef: "run-5", attempt: 5 }),
          ]);
        },
      });
      await page
        .locator(".history-control-card")
        .first()
        .getByRole("spinbutton")
        .fill("50");
      await expect(
        page.locator(".history-table-card .state-pill"),
      ).toContainText("Limit 50");
      await expect(page.locator(".history-table tbody tr")).toHaveCount(5);
      return;
    }
    case "history-network-abort-recent": {
      await openSignedInRoute(page, "/history", {
        overrides: [
          exactRoute("GET", "/v1/tasks/history/recent", async (context) => {
            await context.route.abort();
          }),
        ],
      });
      await expect(page.getByRole("alert")).toContainText(
        /failed to fetch|network|request failed/i,
      );
      return;
    }
    case "history-network-abort-task": {
      await openSignedInRoute(page, "/history", {
        overrides: [
          startsWithRoute(
            "GET",
            "/v1/tasks/default/task-a/history",
            async (context) => {
              await context.route.abort();
            },
          ),
        ],
      });
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.getByRole("alert")).toContainText(
        /failed to fetch|network|request failed/i,
      );
      return;
    }
    case "history-namespace-display": {
      await openSignedInRoute(page, "/history");
      await page.getByLabel("Namespace").fill("default");
      await page.getByLabel("Task name").fill("task-a");
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(page.locator(".history-entry-card")).toContainText(
        "default/agent-a",
      );
      return;
    }
    case "history-recovery-mode-operator": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.taskHistory.set(
            "default/task-operator",
            recentItems([
              makeSummary("task-operator", {
                historyRef: "run-operator",
                recoveryMode: "operator",
              }),
            ]),
          );
        },
      });
      await loadTaskHistory(page, { taskName: "task-operator" });
      await expect(page.locator(".history-entry-card")).toContainText(
        "operator",
      );
      return;
    }
    case "history-task-name-hyphen-dot": {
      const taskName = "task-a.v2-build";
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.taskHistory.set(
            `default/${taskName}`,
            recentItems([
              makeSummary(taskName, {
                historyRef: "run-7",
                attempt: 2,
                runCount: 2,
              }),
            ]),
          );
        },
      });
      await loadTaskHistory(page, { taskName });
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: taskName }),
      ).toBeVisible();
      await expect(page.locator(".history-entry-card")).toContainText("run-7");
      return;
    }
    case "history-recent-limit-200": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-a", { historyRef: "run-1", attempt: 1 }),
            makeSummary("task-b", { historyRef: "run-2", attempt: 2 }),
            makeSummary("task-c", { historyRef: "run-3", attempt: 3 }),
            makeSummary("task-d", { historyRef: "run-4", attempt: 4 }),
            makeSummary("task-e", { historyRef: "run-5", attempt: 5 }),
          ]);
        },
      });
      const recentLimitRequest = page.waitForRequest(
        (request) =>
          request.method() === "GET" &&
          request.url().includes("/v1/tasks/history/recent?limit=200"),
      );
      await page
        .locator(".history-control-card")
        .first()
        .getByRole("spinbutton")
        .fill("200");
      await recentLimitRequest;
      await expect(
        page.locator(".history-table-card .state-pill"),
      ).toContainText("Limit 200");
      await expect(page.locator(".history-table tbody tr")).toHaveCount(5);
      return;
    }
    case "history-task-limit-above-max-clamps": {
      await openSignedInRoute(page, "/history");
      const taskLimitRequest = page.waitForRequest(
        (request) =>
          request.method() === "GET" &&
          request.url().includes("/v1/tasks/default/task-a/history?limit=200"),
      );
      await loadTaskHistory(page, { taskName: "task-a", limit: "999" });
      await taskLimitRequest;
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: "task-a" }),
      ).toBeVisible();
      return;
    }
    case "history-duration-seconds-minutes-matrix": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-seconds", {
              historyRef: "run-seconds",
              lastRunDurationSecs: 59,
            }),
            makeSummary("task-minutes", {
              historyRef: "run-minutes",
              attempt: 2,
              runCount: 2,
              lastRunDurationSecs: 90,
            }),
          ]);
        },
      });
      await expect(page.locator(".history-table tbody tr")).toHaveCount(2);
      await expect(page.getByRole("cell", { name: "59s" })).toBeVisible();
      await expect(page.getByRole("cell", { name: "1.5m" })).toBeVisible();
      return;
    }
    case "history-cost-precision-extremes": {
      await openSignedInRoute(page, "/history", {
        mutateState: (state) => {
          state.recentHistory = recentItems([
            makeSummary("task-fractional", {
              historyRef: "run-fractional",
              lastRunCostUsd: 0.001,
            }),
            makeSummary("task-high-cost", {
              historyRef: "run-high-cost",
              attempt: 2,
              runCount: 2,
              lastRunCostUsd: 999.99,
            }),
          ]);
        },
      });
      await expect(page.locator(".history-table-card")).toContainText("$0.00");
      await expect(page.locator(".history-table-card")).toContainText(
        "$999.99",
      );
      return;
    }
    case "history-accessibility-table-and-landmarks": {
      await openSignedInRoute(page, "/history");
      await expect(page.getByRole("main")).toBeVisible();
      await expect(
        page.getByRole("heading", {
          name: /review recent executions and task-scoped run history/i,
        }),
      ).toBeVisible();
      await expect(page.getByRole("table")).toBeVisible();
      await expect(
        page.getByRole("columnheader", { name: "History ref" }),
      ).toBeVisible();
      await expect(
        page.getByRole("columnheader", { name: "Budget action" }),
      ).toBeVisible();
      return;
    }
    case "history-tablet-viewport": {
      await openSignedInRoute(page, "/history");
      await loadTaskHistory(page, { taskName: "task-a" });
      await expect(
        page.getByRole("heading", {
          name: /review recent executions and task-scoped run history/i,
        }),
      ).toBeVisible();
      await expect(page.getByRole("table")).toBeVisible();
      await expect(
        page
          .locator(".history-entry-card")
          .getByRole("heading", { name: "task-a" }),
      ).toBeVisible();
      return;
    }
    default:
      throw new Error(
        `Unhandled history scenario template: ${scenario.template}`,
      );
  }
}
