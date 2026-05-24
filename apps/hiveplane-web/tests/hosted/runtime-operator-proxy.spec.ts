import { expect, test, type Page } from "@playwright/test";

import type { AuditEventCollection } from "../../src/features/audit/auditQueries";
import type { CurrentClusterResponse } from "../../src/features/cluster/ClusterStatusCard";
import type { TaskExecutionSummaryCollection } from "../../src/features/history/historyQueries";
import type { AgentQuotaView } from "../../src/features/quotas/quotaQueries";
import type { DesiredResourceResponse } from "../../src/features/resources/resourceQueries";
import {
  browserApiRequest,
  cleanupDemoGraph,
  deleteDemoResource,
  seedDemoGraph,
  signIntoDemo,
  type DemoSeed,
} from "../runtime/demo-runtime";

async function expectBrowserApi<T>(page: Page, path: string): Promise<T> {
  const response = await browserApiRequest<T>(page, path);

  expect(
    response.status,
    `Expected ${path} to succeed, got HTTP ${response.status}.`,
  ).toBe(200);
  expect(response.data, `Expected ${path} to return JSON data.`).not.toBeNull();

  return response.data as T;
}

function requireSeed(seed: DemoSeed | undefined): DemoSeed {
  if (!seed) {
    throw new Error("Hosted runtime seed was not created.");
  }

  return seed;
}

function formatTokens(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

async function createTemporaryAgent(
  page: Page,
  seed: DemoSeed,
  agentName: string,
) {
  return browserApiRequest<DesiredResourceResponse>(page, "/v1/agents", {
    method: "POST",
    body: {
      namespace: seed.namespace,
      name: agentName,
      spec: {
        agentRef: seed.agentName,
        scaling: {
          minReplicas: 1,
          maxReplicas: 1,
        },
        budget: {
          maxTokensPerHour: 500,
          maxCostPerDay: "$5.00",
          action: "alert",
        },
        historyConfig: {
          ttl: "7d",
          backend: "s3",
          root: "hiveplane-history",
          credentialsSecret: "history-s3-creds",
          recoveryMode: "resume",
        },
      },
    },
  });
}

if (process.env.HIVEPLANE_HOSTED_RUNTIME_E2E === "1") {
  test.describe.serial("hosted runtime operator/proxy coverage", () => {
    let seeded: DemoSeed | undefined;

    test.beforeAll(async ({ browser }) => {
      const page = await browser.newPage();

      try {
        await signIntoDemo(page);
        seeded = await seedDemoGraph(page);
      } finally {
        await page.close();
      }
    });

    test.afterAll(async ({ browser }) => {
      const page = await browser.newPage();

      try {
        await signIntoDemo(page);
        await cleanupDemoGraph(page, seeded);
      } finally {
        await page.close();
      }
    });

    test("surfaces desired budget changes, live runtime, and audit evidence", async ({
      page,
    }) => {
      const seed = requireSeed(seeded);

      await signIntoDemo(page);

      const cluster = await expectBrowserApi<CurrentClusterResponse>(
        page,
        "/v1/clusters/current",
      );
      expect(cluster.connection_health).toBe("healthy");
      expect(cluster.kubernetes_version).not.toBeNull();
      expect(cluster.operator_version).not.toBeNull();

      const agent = await expectBrowserApi<DesiredResourceResponse>(
        page,
        `/v1/agents/${seed.namespace}/${seed.agentName}`,
      );
      const task = await expectBrowserApi<DesiredResourceResponse>(
        page,
        `/v1/agent-tasks/${seed.namespace}/${seed.taskName}`,
      );
      expect(agent.sync_state).toBe("applied");
      expect(task.sync_state).toBe("applied");

      const quota = await expectBrowserApi<AgentQuotaView>(
        page,
        `/v1/agents/${seed.namespace}/${seed.agentName}/quota`,
      );
      expect(quota.budget?.action).toBe("throttle");
      expect(quota.runtime).not.toBeNull();
      expect(quota.runtime?.currentTokens).toBeGreaterThan(0);
      expect(quota.runtime?.currentCostUsd).toBeGreaterThan(0);

      const taskHistory =
        await expectBrowserApi<TaskExecutionSummaryCollection>(
          page,
          `/v1/tasks/${seed.namespace}/${seed.taskName}/history?limit=10`,
        );
      expect(taskHistory.items.length).toBeGreaterThan(0);

      const latestHistory = taskHistory.items[0];
      expect(latestHistory.recovery.mode).not.toBeNull();
      expect(latestHistory.budget.tokensUsed).not.toBeNull();
      expect(latestHistory.budget.costUsedUsd).not.toBeNull();

      const audit = await expectBrowserApi<AuditEventCollection>(
        page,
        "/v1/audit/events?limit=100",
      );
      const quotaAuditEvent = audit.items.find((item) => {
        const payload = item.payload as {
          budget?: { action?: string };
          changedBudgetFields?: string[];
        };
        return (
          item.eventType === "owner-quota-update" &&
          item.target.kind === "Agent" &&
          item.target.namespace === seed.namespace &&
          item.target.name === seed.agentName &&
          payload.budget?.action === "throttle" &&
          payload.changedBudgetFields?.includes("action") === true
        );
      });
      expect(quotaAuditEvent).toBeTruthy();

      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      await expect(
        page.getByRole("heading", { name: cluster.cluster_name }),
      ).toBeVisible();
      await expect(
        page.getByText(
          `${cluster.kubernetes_version ?? "unknown"} / ${cluster.operator_version ?? "unknown"}`,
        ),
      ).toBeVisible();

      await page.goto("/resources");
      await page.getByRole("button", { name: /Agents/i }).click();
      await expect(
        page.getByRole("button", { name: new RegExp(seed.agentName) }).first(),
      ).toBeVisible();

      await page.goto("/quotas");
      await page.getByLabel("Namespace").fill(seed.namespace);
      await page.getByLabel("Agent name").fill(seed.agentName);
      await page.getByRole("button", { name: "Load quota" }).click();
      await expect(
        page.getByText(
          `Revision-backed quota state for ${seed.namespace}/${seed.agentName}.`,
        ),
      ).toBeVisible();
      await expect(page.getByLabel("Budget action")).toHaveValue("throttle");
      await expect(
        page.getByRole("heading", {
          name: quota.runtime?.budgetStatus ?? "Unknown",
        }),
      ).toBeVisible();
      await expect(
        page.getByText(
          `Enforcement ${quota.runtime?.enforcementAction ?? "none"}.`,
        ),
      ).toBeVisible();
      await expect(
        page.getByText(formatTokens(quota.runtime!.currentTokens)),
      ).toBeVisible();

      await page.goto("/history");
      await page.getByLabel("Namespace").fill(seed.namespace);
      await page.getByLabel("Task name").fill(seed.taskName);
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(
        page.getByRole("heading", { name: latestHistory.task.taskName }),
      ).toBeVisible();
      await expect(
        page.getByRole("cell", { name: latestHistory.task.historyRef }).first(),
      ).toBeVisible();
      await expect(
        page.getByText(latestHistory.recovery.mode ?? "manual").first(),
      ).toBeVisible();

      await page.goto("/audit");
      await page.getByLabel("Limit").fill("25");
      await page.getByLabel("Event type").fill("owner-quota-update");
      await page.getByLabel("Target kind").fill("Agent");
      await page.getByRole("button", { name: "Apply filters" }).click();
      const seededQuotaEvent = page
        .locator(".audit-event-card")
        .filter({ hasText: "owner-quota-update" })
        .filter({ hasText: seed.agentName })
        .first();
      await expect(seededQuotaEvent).toBeVisible();
      await expect(seededQuotaEvent).toContainText("throttle");
    });

    test("surfaces partial desired-resource state and recovery-linked history", async ({
      page,
    }) => {
      const seed = requireSeed(seeded);
      const tempAgentName = `pw-hosted-agent-${Date.now().toString(36)}`;

      await signIntoDemo(page);
      try {
        const createdAgent = await createTemporaryAgent(
          page,
          seed,
          tempAgentName,
        );
        expect(createdAgent.status).toBe(201);
        expect(createdAgent.data?.sync_state).toBe("pending");
        expect(createdAgent.data?.last_synced_at).toBeNull();
        expect(createdAgent.data?.last_sync_error).toBeNull();

        const tempQuota = await expectBrowserApi<AgentQuotaView>(
          page,
          `/v1/agents/${seed.namespace}/${tempAgentName}/quota`,
        );
        expect(tempQuota.budget?.action).toBe("alert");

        await page.goto("/resources");
        await page.getByRole("button", { name: /Agents/i }).click();
        await expect(
          page.getByRole("button", { name: new RegExp(tempAgentName) }).first(),
        ).toBeVisible();

        await page.goto("/quotas");
        await page.getByLabel("Namespace").fill(seed.namespace);
        await page.getByLabel("Agent name").fill(tempAgentName);
        await page.getByRole("button", { name: "Load quota" }).click();
        await expect(
          page.getByText(
            `Revision-backed quota state for ${seed.namespace}/${tempAgentName}.`,
          ),
        ).toBeVisible();
        await expect(
          page.getByRole("heading", { name: "Unknown" }),
        ).toBeVisible();
        await expect(page.getByText("Not recorded").first()).toBeVisible();

        const taskHistory =
          await expectBrowserApi<TaskExecutionSummaryCollection>(
            page,
            `/v1/tasks/${seed.namespace}/${seed.taskName}/history?limit=10`,
          );
        expect(taskHistory.items.length).toBeGreaterThan(0);

        const latestHistory = taskHistory.items[0];
        expect(latestHistory.recovery.mode).not.toBeNull();
        expect(latestHistory.runCount).toBeGreaterThan(0);
        expect(latestHistory.task.historyRef).not.toEqual("");

        await page.goto("/history");
        await page.getByLabel("Namespace").fill(seed.namespace);
        await page.getByLabel("Task name").fill(seed.taskName);
        await page.getByRole("button", { name: "Load task history" }).click();
        await expect(
          page.getByRole("heading", { name: seed.taskName }),
        ).toBeVisible();
        await expect(
          page.getByText(latestHistory.task.historyRef).first(),
        ).toBeVisible();
        await expect(
          page.getByText(latestHistory.recovery.mode ?? "manual").first(),
        ).toBeVisible();
      } finally {
        await deleteDemoResource(
          page,
          `/v1/agents/${seed.namespace}/${tempAgentName}`,
          "temporary agent",
        );
      }
    });
  });
}
