import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import {
  quotaViewFixture,
  type WorkspaceApiMockContext,
  type WorkspaceApiState,
} from "../../helpers";
import { openSignedInRoute, validationError } from "../mock-runtime";
import { exactRoute } from "./shared";
import type { AgentQuotaView } from "../../../src/features/quotas/quotaQueries";

function deferredPromise() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });

  return { promise, resolve };
}

function quotaKey(namespace: string, agentName: string): string {
  return `${namespace}/${agentName}`;
}

function setQuotaView(
  state: WorkspaceApiState,
  namespace: string,
  agentName: string,
  overrides: Partial<AgentQuotaView> = {},
): AgentQuotaView {
  const quota = quotaViewFixture(namespace, agentName, overrides);
  state.quotaViews.set(quotaKey(namespace, agentName), quota);
  return quota;
}

function quotaForm(page: Page) {
  return page.locator(".quota-detail-grid .quota-form");
}

function quotaFeedback(page: Page) {
  return page.locator(".quota-form-feedback");
}

function saveQuotaButton(page: Page) {
  return quotaForm(page).getByRole("button");
}

function quotaField(page: Page, label: string) {
  return quotaForm(page).getByLabel(label);
}

type BudgetFieldValues = {
  maxTokensPerHour?: string;
  maxCostPerDay?: string;
  action?: "" | "pause" | "alert" | "throttle";
  allowedModels?: string;
};

async function updateBudgetFields(
  page: Page,
  fields: BudgetFieldValues,
): Promise<void> {
  if (fields.maxTokensPerHour !== undefined) {
    await quotaField(page, "Max tokens per hour").fill(fields.maxTokensPerHour);
  }

  if (fields.maxCostPerDay !== undefined) {
    await quotaField(page, "Max cost per day").fill(fields.maxCostPerDay);
  }

  if (fields.action !== undefined) {
    await quotaField(page, "Budget action").selectOption(fields.action);
  }

  if (fields.allowedModels !== undefined) {
    await quotaField(page, "Allowed models").fill(fields.allowedModels);
  }
}

function nextSavedQuota(
  state: WorkspaceApiState,
  namespace: string,
  agentName: string,
  budget: AgentQuotaView["budget"],
): AgentQuotaView {
  const key = quotaKey(namespace, agentName);
  const current =
    state.quotaViews.get(key) ??
    quotaViewFixture(namespace, agentName, {
      desiredRevision: 0,
      budget: null,
      runtime: null,
    });
  const next: AgentQuotaView = {
    ...current,
    agent: {
      namespace,
      agentName,
    },
    desiredRevision: current.desiredRevision + 1,
    budget,
  };
  state.quotaViews.set(key, next);
  return next;
}

async function fulfillQuotaSave(
  context: WorkspaceApiMockContext,
): Promise<void> {
  const parts = context.pathname.split("/").filter(Boolean);
  const namespace = parts[2];
  const agentName = parts[3];
  const body = context.request.postDataJSON() as {
    budget: AgentQuotaView["budget"];
  };
  const next = nextSavedQuota(context.state, namespace, agentName, body.budget);
  await context.json(next);
}

function savedBudgetMessage(
  namespace = "default",
  agentName = "agent-a",
  revision = 13,
): string {
  return `Saved budget for ${namespace}/${agentName} at revision ${revision}.`;
}

async function expectSavedBudget(
  page: Page,
  namespace = "default",
  agentName = "agent-a",
  revision = 13,
): Promise<void> {
  await expect(
    page.getByText(savedBudgetMessage(namespace, agentName, revision)),
  ).toBeVisible();
}

async function loadQuota(
  page: Page,
  namespace: string,
  agentName: string,
): Promise<void> {
  await page.goto(`/quotas?namespace=${namespace}&name=${agentName}`);
  await expect(
    page.getByText(
      `Revision-backed quota state for ${namespace}/${agentName}.`,
    ),
  ).toBeVisible();
}

async function goToQuota(
  page: Page,
  namespace: string,
  agentName: string,
): Promise<void> {
  await page.goto(`/quotas?namespace=${namespace}&name=${agentName}`);
}

async function loadDefaultQuota(page: Page): Promise<void> {
  await loadQuota(page, "default", "agent-a");
}

async function saveQuota(page: Page): Promise<void> {
  await saveQuotaButton(page).click();
}

export async function executeQuotaScenario(
  page: Page,
  scenario: MockScenario<"quotas">,
): Promise<void> {
  switch (scenario.template) {
    case "quota-empty": {
      await openSignedInRoute(page, "/quotas");
      await expect(
        page.getByText("Choose an Agent to load its quota."),
      ).toBeVisible();
      return;
    }
    case "quota-load-success": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await expect(page.getByText("Runtime tokens")).toBeVisible();
      return;
    }
    case "quota-load-query": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await expect(
        page.getByText("Revision-backed quota state for default/agent-a."),
      ).toBeVisible();
      return;
    }
    case "quota-load-missing": {
      await openSignedInRoute(
        page,
        "/quotas?namespace=default&name=missing-agent",
      );
      await expect(
        page.getByText("Missing quota default/missing-agent"),
      ).toBeVisible();
      return;
    }
    case "quota-load-error": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        overrides: [
          exactRoute(
            "GET",
            "/v1/agents/default/agent-a/quota",
            async (context) => {
              await context.apiError(500, "Quota route failed.");
            },
          ),
        ],
      });
      await expect(page.getByText("Quota route failed.")).toBeVisible();
      return;
    }
    case "quota-save-success": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await quotaField(page, "Max tokens per hour").fill("24000");
      await quotaField(page, "Max cost per day").fill("$150.00");
      await quotaField(page, "Budget action").selectOption("throttle");
      await quotaField(page, "Allowed models").fill("gpt-5, gpt-4.1");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-save-clear": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await quotaField(page, "Max tokens per hour").fill("");
      await quotaField(page, "Max cost per day").fill("");
      await quotaField(page, "Budget action").selectOption("");
      await quotaField(page, "Allowed models").fill("");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-client-validation": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await quotaField(page, "Max tokens per hour").fill("-1");
      await expect(quotaField(page, "Max tokens per hour")).toHaveValue("-1");
      await quotaForm(page).evaluate((form: HTMLFormElement) => {
        form.dispatchEvent(
          new Event("submit", { bubbles: true, cancelable: true }),
        );
      });
      await expect(page.locator(".quota-form-feedback")).toContainText(
        "Max tokens per hour must be a whole number greater than or equal to 0.",
      );
      return;
    }
    case "quota-server-validation": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        overrides: [
          exactRoute(
            "PUT",
            "/v1/agents/default/agent-a/quota",
            async (context) => {
              await context.apiError(
                422,
                "Invalid Agent quota update",
                validationError("budget", "Budget action is not allowed."),
              );
            },
          ),
        ],
      });
      await quotaField(page, "Budget action").selectOption("pause");
      await saveQuota(page);
      await expect(page.locator(".quota-form-feedback")).toContainText(
        "Invalid Agent quota update",
      );
      await expect(page.locator(".quota-form-feedback")).toContainText(
        "Budget action is not allowed.",
      );
      return;
    }
    case "quota-runtime-absent": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          const quota = quotaViewFixture("default", "agent-a");
          quota.runtime = null;
          state.quotaViews.set("default/agent-a", quota);
        },
      });
      await expect(
        page.locator(".quota-summary-grid").getByText("—").first(),
      ).toBeVisible();
      return;
    }
    case "quota-runtime-warning": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          state.quotaViews.set(
            "default/agent-a",
            quotaViewFixture("default", "agent-a", {
              runtime: {
                currentTokens: 15000,
                currentCostUsd: 25.5,
                budgetStatus: "throttled",
                enforcementAction: "throttle",
                enforcementReason: "Budget exceeded.",
                sourceKind: "Agent",
                sourceRef: "default/agent-a",
                capturedAt: "2026-04-03T00:05:00Z",
              },
            }),
          );
        },
      });
      await expect(
        page.getByRole("heading", { name: "throttled" }),
      ).toBeVisible();
      await expect(page.getByText("Budget exceeded.")).toBeVisible();
      return;
    }
    case "quota-mobile": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await expect(
        page.getByRole("heading", { name: "default/agent-a" }),
      ).toBeVisible();
      await expect(saveQuotaButton(page)).toBeVisible();
      return;
    }
    case "quota-budget-action-pause": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Budget action").selectOption("pause");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-budget-action-throttle": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Budget action").selectOption("throttle");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-budget-action-unset": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Budget action").selectOption("");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-max-tokens-zero": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max tokens per hour").fill("0");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-max-tokens-large": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max tokens per hour").fill("999999");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-max-tokens-decimal": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max tokens per hour").fill("100.5");
      await saveQuota(page);
      await expect(quotaField(page, "Max tokens per hour")).toHaveValue(
        "100.5",
      );
      return;
    }
    case "quota-cost-zero": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max cost per day").fill("$0.00");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-cost-small-precision": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max cost per day").fill("$0.01");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-allowed-models-single": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Allowed models").fill("gpt-5");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-allowed-models-many": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Allowed models").fill(
        "gpt-5, gpt-4.1, gpt-4o, gpt-4o-mini, claude, gemini, mistral, llama, qwen, deepseek",
      );
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-switch-agent": {
      await openSignedInRoute(page, "/quotas", {
        mutateState: (state) => {
          state.quotaViews.set(
            "default/agent-b",
            quotaViewFixture("default", "agent-b", {
              desiredRevision: 21,
              runtime: {
                currentTokens: 3200,
                currentCostUsd: 8.1,
                budgetStatus: "healthy",
                enforcementAction: "none",
                enforcementReason: null,
                sourceKind: "Agent",
                sourceRef: "default/agent-b",
                capturedAt: "2026-04-03T00:05:00Z",
              },
            }),
          );
        },
      });
      await loadDefaultQuota(page);
      await loadQuota(page, "default", "agent-b");
      await expect(
        page.getByText("Revision-backed quota state for default/agent-b."),
      ).toBeVisible();
      return;
    }
    case "quota-null-budget": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          const quota = quotaViewFixture("default", "agent-a");
          quota.budget = null;
          quota.runtime = null;
          state.quotaViews.set("default/agent-a", quota);
        },
      });
      await expect(quotaField(page, "Max tokens per hour")).toHaveValue("");
      await expect(quotaField(page, "Max cost per day")).toHaveValue("");
      await expect(quotaField(page, "Allowed models")).toHaveValue("");
      return;
    }
    case "quota-runtime-paused": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          state.quotaViews.set(
            "default/agent-a",
            quotaViewFixture("default", "agent-a", {
              runtime: {
                currentTokens: 19000,
                currentCostUsd: 31.25,
                budgetStatus: "paused",
                enforcementAction: "pause",
                enforcementReason: "Budget paused.",
                sourceKind: "Agent",
                sourceRef: "default/agent-a",
                capturedAt: "2026-04-03T00:05:00Z",
              },
            }),
          );
        },
      });
      await expect(page.getByRole("heading", { name: "paused" })).toBeVisible();
      await expect(page.getByText("Budget paused.")).toBeVisible();
      return;
    }
    case "quota-runtime-healthy": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await expect(
        page.getByRole("heading", { name: "healthy" }),
      ).toBeVisible();
      await expect(page.getByText("Enforcement none.")).toBeVisible();
      return;
    }
    case "quota-picker-empty-namespace": {
      await openSignedInRoute(page, "/quotas");
      await expect(
        page.getByText("Choose an Agent to load its quota."),
      ).toBeVisible();
      return;
    }
    case "quota-picker-empty-agent": {
      await openSignedInRoute(page, "/quotas");
      await expect(
        page.getByText("Choose an Agent to load its quota."),
      ).toBeVisible();
      return;
    }
    case "quota-picker-both-empty": {
      await openSignedInRoute(page, "/quotas");
      await expect(
        page.getByText("Choose an Agent to load its quota."),
      ).toBeVisible();
      return;
    }
    case "quota-deep-link-missing-agent": {
      await openSignedInRoute(
        page,
        "/quotas?namespace=default&name=nonexistent",
      );
      await expect(
        page.getByText("Missing quota default/nonexistent"),
      ).toBeVisible();
      return;
    }
    case "quota-save-one-field": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await quotaField(page, "Max tokens per hour").fill("13000");
      await saveQuota(page);
      await expect(
        page.getByText("Saved budget for default/agent-a at revision 13."),
      ).toBeVisible();
      return;
    }
    case "quota-network-abort-load": {
      await openSignedInRoute(page, "/quotas", {
        overrides: [
          exactRoute(
            "GET",
            "/v1/agents/default/agent-a/quota",
            async (context) => {
              await context.route.abort("connectionfailed");
            },
          ),
        ],
      });
      await goToQuota(page, "default", "agent-a");
      await expect(page.getByRole("alert")).toBeVisible();
      return;
    }
    case "quota-network-abort-save": {
      await openSignedInRoute(page, "/quotas", {
        overrides: [
          exactRoute(
            "PUT",
            "/v1/agents/default/agent-a/quota",
            async (context) => {
              await context.route.abort("connectionfailed");
            },
          ),
        ],
      });
      await loadDefaultQuota(page);
      await quotaField(page, "Max tokens per hour").fill("24000");
      await saveQuota(page);
      await expect(page.locator(".quota-form-feedback")).toBeVisible();
      return;
    }
    case "quota-form-labels-accessible": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await expect(quotaField(page, "Max tokens per hour")).toBeVisible();
      await expect(quotaField(page, "Max cost per day")).toBeVisible();
      await expect(quotaField(page, "Budget action")).toBeVisible();
      await expect(quotaField(page, "Allowed models")).toBeVisible();
      await expect(saveQuotaButton(page)).toBeVisible();
      return;
    }
    case "quota-budget-action-alert": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          setQuotaView(state, "default", "agent-a", {
            budget: {
              maxTokensPerHour: 12000,
              maxCostPerDay: "100",
              action: null,
              allowedModels: ["gpt-5", "gpt-4.1"],
            },
          });
        },
      });
      await updateBudgetFields(page, { action: "alert" });
      await saveQuota(page);
      await expect(quotaField(page, "Budget action")).toHaveValue("alert");
      await expectSavedBudget(page);
      return;
    }
    case "quota-cost-hundred": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          setQuotaView(state, "default", "agent-a", {
            budget: {
              maxTokensPerHour: 12000,
              maxCostPerDay: "75",
              action: "alert",
              allowedModels: ["gpt-5", "gpt-4.1"],
            },
          });
        },
      });
      await updateBudgetFields(page, { maxCostPerDay: "100" });
      await saveQuota(page);
      await expect(quotaField(page, "Max cost per day")).toHaveValue("100");
      await expectSavedBudget(page);
      return;
    }
    case "quota-cost-hundred-point-fifty": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await updateBudgetFields(page, { maxCostPerDay: "100.50" });
      await saveQuota(page);
      await expect(quotaField(page, "Max cost per day")).toHaveValue("100.50");
      await expectSavedBudget(page);
      return;
    }
    case "quota-cost-thousandth": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await updateBudgetFields(page, { maxCostPerDay: "0.001" });
      await saveQuota(page);
      await expect(quotaField(page, "Max cost per day")).toHaveValue("0.001");
      await expectSavedBudget(page);
      return;
    }
    case "quota-allowed-models-whitespace": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await updateBudgetFields(page, { allowedModels: "   ,   " });
      await saveQuota(page);
      await expect(quotaField(page, "Allowed models")).toHaveValue("");
      await expectSavedBudget(page);
      return;
    }
    case "quota-runtime-exceeded-none": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a", {
        mutateState: (state) => {
          setQuotaView(state, "default", "agent-a", {
            runtime: {
              currentTokens: 19000,
              currentCostUsd: 42.75,
              budgetStatus: "exceeded",
              enforcementAction: "none",
              enforcementReason: null,
              sourceKind: "Agent",
              sourceRef: "default/agent-a",
              capturedAt: "2026-04-03T00:05:00Z",
            },
          });
        },
      });
      await expect(
        page.getByRole("heading", { name: "Over budget" }),
      ).toBeVisible();
      await expect(page.getByText("Enforcement none.")).toBeVisible();
      return;
    }
    case "quota-reload-after-save": {
      await openSignedInRoute(page, "/quotas?namespace=default&name=agent-a");
      await updateBudgetFields(page, {
        maxTokensPerHour: "24000",
        maxCostPerDay: "100.50",
        allowedModels: "gpt-5, gpt-4.1, gpt-4o",
      });
      await saveQuota(page);
      await expectSavedBudget(page);
      await page.reload();
      await expect(
        page.getByRole("heading", { name: "default/agent-a" }),
      ).toBeVisible();
      await expect(quotaField(page, "Max tokens per hour")).toHaveValue(
        "24000",
      );
      await expect(quotaField(page, "Max cost per day")).toHaveValue("100.50");
      await expect(quotaField(page, "Allowed models")).toHaveValue(
        "gpt-5, gpt-4.1, gpt-4o",
      );
      return;
    }
    case "quota-switch-agent-reset": {
      await openSignedInRoute(page, "/quotas", {
        mutateState: (state) => {
          setQuotaView(state, "default", "agent-b", {
            desiredRevision: 21,
            budget: {
              maxTokensPerHour: 42000,
              maxCostPerDay: "0.001",
              action: "pause",
              allowedModels: ["claude", "gpt-4o-mini"],
            },
            runtime: {
              currentTokens: 3200,
              currentCostUsd: 8.1,
              budgetStatus: "healthy",
              enforcementAction: "none",
              enforcementReason: null,
              sourceKind: "Agent",
              sourceRef: "default/agent-b",
              capturedAt: "2026-04-03T00:05:00Z",
            },
          });
        },
      });
      await loadDefaultQuota(page);
      await updateBudgetFields(page, {
        maxTokensPerHour: "777",
        maxCostPerDay: "999.99",
        action: "throttle",
        allowedModels: "draft-model",
      });
      await loadQuota(page, "default", "agent-b");
      await expect(
        page.getByRole("heading", { name: "default/agent-b" }),
      ).toBeVisible();
      await expect(quotaField(page, "Max tokens per hour")).toHaveValue(
        "42000",
      );
      await expect(quotaField(page, "Max cost per day")).toHaveValue("0.001");
      await expect(quotaField(page, "Budget action")).toHaveValue("pause");
      await expect(quotaField(page, "Allowed models")).toHaveValue(
        "claude, gpt-4o-mini",
      );
      return;
    }
    case "quota-save-loading-state": {
      const pendingSave = deferredPromise();
      await openSignedInRoute(page, "/quotas", {
        overrides: [
          exactRoute(
            "PUT",
            "/v1/agents/default/agent-a/quota",
            async (context) => {
              await pendingSave.promise;
              await fulfillQuotaSave(context);
            },
          ),
        ],
      });
      await loadDefaultQuota(page);
      await updateBudgetFields(page, { maxTokensPerHour: "24000" });
      const saveButton = saveQuotaButton(page);
      await saveQuota(page);
      await expect(saveButton).toHaveText("Saving...");
      await expect(saveButton).toBeDisabled();
      await expect(quotaField(page, "Max tokens per hour")).toBeDisabled();
      pendingSave.resolve();
      await expectSavedBudget(page);
      return;
    }
    case "quota-feedback-live-region": {
      await openSignedInRoute(page, "/quotas");
      await loadDefaultQuota(page);
      await updateBudgetFields(page, { maxTokensPerHour: "18000" });
      await saveQuota(page);
      await expect(quotaFeedback(page)).toHaveAttribute("aria-live", "polite");
      await expect(quotaFeedback(page)).toContainText(savedBudgetMessage());
      return;
    }
    default: {
      throw new Error(
        `Unhandled quota mock scenario template: ${scenario.template}`,
      );
    }
  }
}
