import { expect, type Page } from "@playwright/test";
import type { DemoScenario } from "../catalog/scenarios.mjs";

const demoDefaults = {
  email: process.env.HIVEPLANE_DEMO_EMAIL ?? "owner@demo.hiveplane.test",
  password: process.env.HIVEPLANE_DEMO_PASSWORD ?? "correct-password",
  namespace: process.env.HIVEPLANE_DEMO_NAMESPACE ?? "default",
  minioBucket: process.env.HIVEPLANE_DEMO_HISTORY_BUCKET ?? "hiveplane-history",
  echoAgentImage:
    process.env.ECHO_AGENT_IMAGE ?? "ghcr.io/hiveplane/echo-agent:latest",
};

export interface DemoSeed {
  namespace: string;
  agentName: string;
  taskName: string;
}

export interface BrowserApiResponse<T = unknown> {
  ok: boolean;
  status: number;
  data: T | null;
}

interface SyncStateResponse {
  sync_state?: string;
}

interface QuotaRuntimeVisibilityResponse {
  budget?: {
    action?: string | null;
  } | null;
  runtime?: {
    currentTokens?: number | null;
  } | null;
}

interface TaskHistoryVisibilityEntry {
  recovery?: {
    mode?: string | null;
  } | null;
  budget?: {
    tokensUsed?: number | null;
  } | null;
}

interface TaskHistoryVisibilityResponse {
  items?: TaskHistoryVisibilityEntry[];
}

interface AuditVisibilityItem {
  eventType?: string;
  target?: {
    kind?: string;
    namespace?: string;
    name?: string;
  } | null;
}

interface AuditVisibilityResponse {
  items?: AuditVisibilityItem[];
}

export async function browserApiRequest<T>(
  page: Page,
  path: string,
  init: {
    method?: string;
    body?: unknown;
  } = {},
): Promise<BrowserApiResponse<T>> {
  return page.evaluate(
    async ({ path: requestPath, init: requestInit }) => {
      const headers = new Headers({
        accept: "application/json",
      });

      if (requestInit.body !== undefined) {
        headers.set("content-type", "application/json");
      }

      const response = await fetch(requestPath, {
        method: requestInit.method ?? "GET",
        body:
          requestInit.body === undefined
            ? undefined
            : JSON.stringify(requestInit.body),
        headers,
        credentials: "include",
      });
      const contentType = response.headers.get("content-type") ?? "";
      const raw = await response.text();
      let data: unknown = null;

      if (raw.length > 0) {
        if (contentType.includes("application/json")) {
          try {
            data = JSON.parse(raw) as unknown;
          } catch {
            data = raw;
          }
        } else {
          data = raw;
        }
      }

      return {
        ok: response.ok,
        status: response.status,
        data,
      };
    },
    { path, init },
  ) as Promise<BrowserApiResponse<T>>;
}

async function waitForCondition<T>(
  label: string,
  predicate: () => Promise<T | null>,
  timeoutMs = 240_000,
  intervalMs = 2_000,
): Promise<T> {
  const deadline = Date.now() + timeoutMs;

  while (Date.now() < deadline) {
    const result = await predicate();
    if (result !== null) {
      return result;
    }

    await new Promise((resolve) => setTimeout(resolve, intervalMs));
  }

  throw new Error(`Timed out waiting for ${label}.`);
}

export async function signIntoDemo(page: Page): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Email").fill(demoDefaults.email);
  await page.getByLabel("Password").fill(demoDefaults.password);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/dashboard$/);
  await expect(
    page.getByRole("heading", { name: "Control plane dashboard" }),
  ).toBeVisible();
}

export async function seedDemoGraph(page: Page): Promise<DemoSeed> {
  const runId = Date.now().toString(36);
  const seed: DemoSeed = {
    namespace: demoDefaults.namespace,
    agentName: `pw-demo-agent-${runId}`,
    taskName: `pw-demo-task-${runId}`,
  };

  const createAgent = await browserApiRequest(page, "/v1/agents", {
    method: "POST",
    body: {
      namespace: seed.namespace,
      name: seed.agentName,
      spec: {
        agentRef: seed.agentName,
        scaling: {
          minReplicas: 1,
          maxReplicas: 1,
        },
        budget: {
          maxTokensPerHour: 1000,
          maxCostPerDay: "$10.00",
          action: "alert",
        },
        historyConfig: {
          ttl: "7d",
          backend: "s3",
          root: demoDefaults.minioBucket,
          credentialsSecret: "history-s3-creds",
          recoveryMode: "resume",
        },
      },
    },
  });
  if (createAgent.status !== 201) {
    throw new Error(
      `Failed to create demo agent (HTTP ${createAgent.status}).`,
    );
  }

  const createTask = await browserApiRequest(page, "/v1/agent-tasks", {
    method: "POST",
    body: {
      namespace: seed.namespace,
      name: seed.taskName,
      spec: {
        agentRef: seed.agentName,
        retries: 1,
        input: {
          prompt:
            "RETRY_ONCE: prove hosted runtime recovery, history capture, and audit visibility",
        },
        timeout: "2m",
      },
    },
  });
  if (createTask.status !== 201) {
    throw new Error(`Failed to create demo task (HTTP ${createTask.status}).`);
  }

  const quotaUpdate = await browserApiRequest(
    page,
    `/v1/agents/${seed.namespace}/${seed.agentName}/quota`,
    {
      method: "PUT",
      body: {
        budget: {
          maxTokensPerHour: 1500,
          maxCostPerDay: "$25.00",
          action: "throttle",
        },
      },
    },
  );
  if (quotaUpdate.status !== 200) {
    throw new Error(
      `Failed to update demo quota (HTTP ${quotaUpdate.status}).`,
    );
  }

  await waitForCondition("applied Agent sync", async () => {
    const response = await browserApiRequest<SyncStateResponse>(
      page,
      `/v1/agents/${seed.namespace}/${seed.agentName}`,
    );
    return response.ok && response.data?.sync_state === "applied"
      ? response.data
      : null;
  });

  await waitForCondition("applied Agent sync", async () => {
    const response = await browserApiRequest<SyncStateResponse>(
      page,
      `/v1/agents/${seed.namespace}/${seed.agentName}`,
    );
    return response.ok && response.data?.sync_state === "applied"
      ? response.data
      : null;
  });

  await waitForCondition("applied AgentTask sync", async () => {
    const response = await browserApiRequest<SyncStateResponse>(
      page,
      `/v1/agent-tasks/${seed.namespace}/${seed.taskName}`,
    );
    return response.ok && response.data?.sync_state === "applied"
      ? response.data
      : null;
  });

  await waitForCondition("quota runtime visibility", async () => {
    const response = await browserApiRequest<QuotaRuntimeVisibilityResponse>(
      page,
      `/v1/agents/${seed.namespace}/${seed.agentName}/quota`,
    );
    return response.ok &&
      response.data?.budget?.action === "throttle" &&
      (response.data?.runtime?.currentTokens ?? 0) > 0
      ? response.data
      : null;
  });

  await waitForCondition("task history visibility", async () => {
    const response = await browserApiRequest<TaskHistoryVisibilityResponse>(
      page,
      `/v1/tasks/${seed.namespace}/${seed.taskName}/history?limit=10`,
    );
    if (
      !response.ok ||
      !Array.isArray(response.data?.items) ||
      response.data.items.length === 0
    ) {
      return null;
    }

    const latest = response.data.items[0];
    return latest?.recovery?.mode != null &&
      latest?.budget?.tokensUsed !== undefined
      ? response.data
      : null;
  });

  await waitForCondition("audit visibility", async () => {
    const response = await browserApiRequest<AuditVisibilityResponse>(
      page,
      "/v1/audit/events?limit=100",
    );
    if (!response.ok || !Array.isArray(response.data?.items)) {
      return null;
    }

    const hasAgentEvent = response.data.items.some(
      (item) =>
        item?.eventType === "owner-quota-update" &&
        item?.target?.kind === "Agent" &&
        item?.target?.namespace === seed.namespace &&
        item?.target?.name === seed.agentName,
    );

    return hasAgentEvent ? response.data : null;
  });

  return seed;
}

export async function deleteDemoResource(
  page: Page,
  path: string,
  label: string,
): Promise<void> {
  const response = await browserApiRequest(page, path, {
    method: "DELETE",
  });

  if (response.status === 200 || response.status === 404) {
    return;
  }

  throw new Error(`Failed to delete ${label} (HTTP ${response.status}).`);
}

export async function cleanupDemoGraph(
  page: Page,
  seed: DemoSeed | undefined,
): Promise<void> {
  if (!seed) {
    return;
  }

  await deleteDemoResource(
    page,
    `/v1/agent-tasks/${seed.namespace}/${seed.taskName}`,
    "demo task",
  );
  await deleteDemoResource(
    page,
    `/v1/agents/${seed.namespace}/${seed.agentName}`,
    "demo agent",
  );
}

export async function executeDemoScenario(
  page: Page,
  scenario: DemoScenario,
  seed: DemoSeed,
): Promise<void> {
  switch (scenario.template) {
    case "demo-dashboard": {
      await signIntoDemo(page);
      await expect(page.locator(".shell-session")).toContainText(
        demoDefaults.email,
      );
      return;
    }
    case "demo-bootstrap": {
      await signIntoDemo(page);
      await page.goto("/bootstrap");
      await page
        .getByLabel("Cluster name")
        .fill(`pw-${Date.now().toString(36)}`);
      await page.getByRole("button", { name: "Generate bundle" }).click();
      await expect(
        page.locator(".bootstrap-bundle-panel .card-heading h3"),
      ).toContainText("bootstrap");
      await expect(
        page.getByRole("button", { name: "Download archive" }),
      ).toBeEnabled();
      const download = page.waitForEvent("download");
      await page.getByRole("button", { name: "Download archive" }).click();
      expect((await download).suggestedFilename()).toMatch(
        /bootstrap.*\.tar\.gz$/,
      );
      return;
    }
    case "demo-resources-manifest": {
      await signIntoDemo(page);
      await page.goto("/resources");
      await page.getByRole("button", { name: /Agents/i }).click();
      await expect(page.getByText(seed.agentName)).toBeVisible();
      await page.goto(
        `/manifests?kind=Agent&namespace=${encodeURIComponent(seed.namespace)}&name=${encodeURIComponent(seed.agentName)}`,
      );
      await expect(
        page.getByRole("heading", {
          name: `Agent ${seed.namespace}/${seed.agentName}`,
        }),
      ).toBeVisible();
      return;
    }
    case "demo-quotas": {
      await signIntoDemo(page);
      await page.goto("/quotas");
      await page.getByLabel("Namespace").fill(seed.namespace);
      await page.getByLabel("Agent name").fill(seed.agentName);
      await page.getByRole("button", { name: "Load quota" }).click();
      await expect(
        page.getByText(
          `Revision-backed quota state for ${seed.namespace}/${seed.agentName}.`,
        ),
      ).toBeVisible();
      return;
    }
    case "demo-history": {
      await signIntoDemo(page);
      await page.goto("/history");
      await page.getByLabel("Namespace").fill(seed.namespace);
      await page.getByLabel("Task name").fill(seed.taskName);
      await page.getByRole("button", { name: "Load task history" }).click();
      await expect(
        page.getByRole("heading", { name: seed.taskName }),
      ).toBeVisible();
      return;
    }
    case "demo-audit": {
      await signIntoDemo(page);
      await page.goto("/audit");
      await page.getByLabel("Event type").fill("owner-quota-update");
      await page.getByLabel("Target kind").fill("Agent");
      await page.getByRole("button", { name: "Apply filters" }).click();
      const seededQuotaEvent = page
        .locator(".audit-event-card")
        .filter({ hasText: "owner-quota-update" })
        .filter({ hasText: seed.agentName })
        .first();
      await expect(seededQuotaEvent).toBeVisible();
      await expect(seededQuotaEvent).toContainText("Agent");
      return;
    }
    case "demo-session": {
      await signIntoDemo(page);
      await page.reload();
      await expect(page).toHaveURL(/\/$/);
      await expect(
        page.getByRole("button", { name: "Sign out" }),
      ).toBeVisible();
      await page.getByRole("button", { name: "Sign out" }).click();
      await expect(page).toHaveURL(/\/login$/);
      return;
    }
  }

  throw new Error(`Unhandled demo scenario template: ${scenario.template}`);
}
