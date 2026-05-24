import type { Page, Request, Route } from "@playwright/test";

import type { BootstrapBundleResponse } from "../src/features/bootstrap/BootstrapBundlePanel";
import type { BootstrapSettings } from "../src/features/bootstrap/BootstrapSettingsForm";
import type { CurrentClusterResponse } from "../src/features/cluster/ClusterStatusCard";
import type { AuditEventCollection } from "../src/features/audit/auditQueries";
import type { TaskExecutionSummaryCollection } from "../src/features/history/historyQueries";
import type {
  AgentQuotaView,
  CompanyQuotaView,
} from "../src/features/quotas/quotaQueries";
import type {
  LlmSecretRef,
  ModelProfile,
} from "../src/features/llm/llmQueries";
import type {
  DesiredResourceCollectionResponse,
  DesiredResourceResponse,
  ManagedResourceKindName,
} from "../src/features/resources/resourceQueries";
import type { WorkspaceSession } from "../src/lib/session";

interface CompanyResponse {
  id: string;
  display_name: string;
  slug: string;
}

interface RenderManifestResponse {
  kind: string;
  name: string;
  namespace: string;
  yaml: string;
}

interface ManifestRequestPayload {
  kind: string;
  mode?: "create" | "edit";
  name: string;
  namespace: string;
  spec: Record<string, unknown>;
}

export interface WorkspaceApiState {
  signedIn: boolean;
  session: WorkspaceSession;
  company: CompanyResponse;
  cluster: CurrentClusterResponse;
  bootstrapSettings: BootstrapSettings;
  bootstrapBundle: BootstrapBundleResponse | null;
  quotaViews: Map<string, AgentQuotaView>;
  companyQuota: CompanyQuotaView;
  llmSecretRefs: LlmSecretRef[];
  modelProfiles: ModelProfile[];
  resources: Map<ManagedResourceKindName, DesiredResourceResponse[]>;
  recentHistory: TaskExecutionSummaryCollection;
  taskHistory: Map<string, TaskExecutionSummaryCollection>;
  auditEvents: AuditEventCollection;
}

export interface WorkspaceApiMockContext {
  route: Route;
  request: Request;
  url: URL;
  pathname: string;
  method: string;
  searchParams: URLSearchParams;
  state: WorkspaceApiState;
  json: (body: unknown, status?: number) => Promise<void>;
  text: (
    body: string,
    status?: number,
    headers?: Record<string, string>,
  ) => Promise<void>;
  apiError: (
    status: number,
    message: string,
    details?: Record<string, unknown>,
  ) => Promise<void>;
}

export type WorkspaceApiMockOverride = (
  context: WorkspaceApiMockContext,
) => Promise<boolean | void> | boolean | void;

export interface InstallWorkspaceApiMockOptions {
  signedIn?: boolean;
  mutateState?: (state: WorkspaceApiState) => void;
  overrides?: WorkspaceApiMockOverride[];
}

const sessionFixture: WorkspaceSession = {
  user_id: "b26f0a3f-1df5-4c34-8997-17e3fcd5b6d2",
  company_id: "78bfad4f-6f6e-4ef1-bcf1-9cb7c7e2fb1b",
  email: "owner@example.com",
};

const companyFixture: CompanyResponse = {
  id: "cccccccc-cccc-cccc-cccc-cccccccccccc",
  display_name: "Acme Control",
  slug: "acme",
};

const clusterFixture: CurrentClusterResponse = {
  cluster_id: "dddddddd-dddd-dddd-dddd-dddddddddddd",
  cluster_name: "kind-dev",
  namespace: "hiveplane-system",
  helm_release_name: "hiveplane-dev",
  registered_at: "2026-04-03T00:00:00Z",
  last_heartbeat_at: "2026-04-03T00:01:00Z",
  kubernetes_version: "v1.31.0",
  operator_version: "0.16.0",
  connection_health: "healthy",
};

const bootstrapSettingsFixture: BootstrapSettings = {
  clusterName: "acme-cluster",
  namespace: "hiveplane",
  helmReleaseName: "hiveplane",
};

export function resourceFixture(
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
  spec: Record<string, unknown>,
  options: Partial<DesiredResourceResponse> = {},
): DesiredResourceResponse {
  return {
    kind,
    namespace,
    name,
    spec,
    desired_revision: options.desired_revision ?? 1,
    sync_state: options.sync_state ?? "applied",
    last_synced_at: options.last_synced_at ?? "2026-04-03T00:02:00Z",
    last_sync_error: options.last_sync_error ?? null,
    deleted_at: options.deleted_at ?? null,
  };
}

export function quotaViewFixture(
  namespace: string,
  agentName: string,
  overrides: Partial<AgentQuotaView> = {},
): AgentQuotaView {
  return {
    agent: { namespace, agentName },
    desiredRevision: overrides.desiredRevision ?? 12,
    budget: overrides.budget ?? {
      maxTokensPerHour: 12000,
      maxCostPerDay: "100",
      action: "alert",
      allowedModels: ["gpt-5", "gpt-4.1"],
    },
    runtime: overrides.runtime ?? {
      currentTokens: 9800,
      currentCostUsd: 18.42,
      budgetStatus: "healthy",
      enforcementAction: "none",
      enforcementReason: null,
      sourceKind: "Agent",
      sourceRef: "default/agent-a",
      capturedAt: "2026-04-03T00:05:00Z",
    },
  };
}

export function historySummaryFixture(
  taskName: string,
  namespace: string,
  agentName: string,
  historyRef: string,
  attempt: number,
  runCount: number,
): TaskExecutionSummaryCollection {
  return {
    items: [
      {
        task: {
          namespace,
          agentName,
          taskName,
          historyRef,
          attempt,
        },
        lastRunCostUsd: 1.25,
        lastRunDurationSecs: 42,
        runCount,
        recovery: {
          mode: "operator",
          detail: "retry",
        },
        budget: {
          tokensUsed: 10,
          costUsedUsd: 1.25,
          budgetAction: "allow",
        },
        summaryTimestamp: "2026-04-03T00:05:00Z",
        capturedAt: "2026-04-03T00:05:00Z",
      },
    ],
  };
}

export function auditEventsFixture(limit: number): AuditEventCollection {
  return {
    items: [
      {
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
      },
      {
        actorType: "cluster",
        actorId: "cluster-1",
        eventType: "cluster-sync-report",
        outcome: "succeeded",
        target: {
          kind: "AgentTask",
          namespace: "default",
          name: "task-a",
        },
        payload: {
          revision: 4,
          syncState: "applied",
        },
        occurredAt: "2026-04-03T00:07:00Z",
      },
    ].slice(0, limit),
  };
}

export function createWorkspaceApiState(): WorkspaceApiState {
  const resources = new Map<ManagedResourceKindName, DesiredResourceResponse[]>(
    [
      [
        "Agent",
        [
          resourceFixture("Agent", "default", "assistant-agent", {
            template: {
              image: "ghcr.io/hiveplane/assistant:1.0.0",
              runtime: "python",
              model: {
                provider: "openai",
                name: "gpt-5",
              },
            },
          }),
        ],
      ],
      [
        "AgentTask",
        [
          resourceFixture("AgentTask", "default", "task-a", {
            agentRef: "assistant-agent",
            input: { prompt: "Summarize the latest task run." },
            timeout: "15m",
            retries: 1,
            output: { type: "configmap", target: "default/task-a-output" },
          }),
        ],
      ],
    ],
  );

  return {
    signedIn: false,
    session: { ...sessionFixture },
    company: { ...companyFixture },
    cluster: { ...clusterFixture },
    bootstrapSettings: { ...bootstrapSettingsFixture },
    bootstrapBundle: null,
    quotaViews: new Map([
      ["default/agent-a", quotaViewFixture("default", "agent-a")],
    ]),
    companyQuota: {
      companyId: sessionFixture.company_id,
      budget: {
        maxTokensPerHour: 40000,
        maxCostPerDay: "250",
        action: "pause",
        allowedModels: null,
      },
      runtime: {
        currentTokens: 1200,
        currentCostUsd: 14.2,
        budgetStatus: "ok",
        enforcementAction: null,
        enforcementReason: "company shared quota within budget",
        capturedAt: "2026-04-03T00:05:00Z",
        pausedAgents: 0,
      },
    },
    llmSecretRefs: [
      {
        name: "openai-credentials",
        provider: "openai",
        namespace: "default",
        secretName: "openai-credentials",
        description: "Default OpenAI key",
      },
      {
        name: "anthropic-credentials",
        provider: "anthropic",
        namespace: "default",
        secretName: "anthropic-credentials",
        description: "Default Anthropic key",
      },
    ],
    modelProfiles: [
      {
        name: "gpt-5-standard",
        provider: "openai",
        modelName: "gpt-5",
        defaultSecretRef: "openai-credentials",
        description: "Default GPT-5 profile",
      },
    ],
    resources,
    recentHistory: {
      items: [
        {
          task: {
            namespace: "default",
            agentName: "agent-a",
            taskName: "task-a",
            historyRef: "run-1",
            attempt: 1,
          },
          lastRunCostUsd: 1.25,
          lastRunDurationSecs: 42,
          runCount: 3,
          recovery: {
            mode: "operator",
            detail: "retry",
          },
          budget: {
            tokensUsed: 10,
            costUsedUsd: 1.25,
            budgetAction: "allow",
          },
          summaryTimestamp: "2026-04-03T00:05:00Z",
          capturedAt: "2026-04-03T00:05:00Z",
        },
      ],
    },
    taskHistory: new Map([
      [
        "default/task-a",
        historySummaryFixture("task-a", "default", "agent-a", "run-1", 1, 3),
      ],
    ]),
    auditEvents: auditEventsFixture(2),
  };
}

export function jsonResponse(
  route: Route,
  body: unknown,
  status = 200,
): Promise<void> {
  return route.fulfill({
    status,
    contentType: "application/json",
    body: JSON.stringify(body),
  });
}

export function textResponse(
  route: Route,
  body: string,
  status = 200,
  headers: Record<string, string> = {},
): Promise<void> {
  return route.fulfill({
    status,
    contentType: "text/plain",
    headers,
    body,
  });
}

export function apiErrorResponse(
  route: Route,
  status: number,
  message: string,
  details: Record<string, unknown> = {},
): Promise<void> {
  return jsonResponse(
    route,
    {
      message,
      error: message,
      ...details,
    },
    status,
  );
}

function manifestYaml(body: ManifestRequestPayload): string {
  return [
    `kind: ${body.kind}`,
    "metadata:",
    `  name: ${body.name}`,
    `  namespace: ${body.namespace}`,
    "spec:",
    `  source: ${body.mode ?? "resource"}`,
    `  fieldCount: ${Object.keys(body.spec).length}`,
  ].join("\n");
}

function updateResourceCollection(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
  next: DesiredResourceResponse,
): void {
  const items = state.resources.get(kind) ?? [];
  const index = items.findIndex(
    (resource) =>
      resource.namespace === next.namespace && resource.name === next.name,
  );

  if (index === -1) {
    state.resources.set(kind, [...items, next]);
    return;
  }

  const clone = [...items];
  clone[index] = next;
  state.resources.set(kind, clone);
}

function readKindFromPath(pathname: string): ManagedResourceKindName | null {
  const matches = [
    ["/v1/agents", "Agent"],
    ["/v1/agent-tasks", "AgentTask"],
  ] as const;

  for (const [prefix, kind] of matches) {
    if (pathname.startsWith(prefix)) {
      return kind;
    }
  }

  return null;
}

function resourceDetailKey(
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): string {
  return `${kind}:${namespace}/${name}`;
}

function readResourceDetail(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): DesiredResourceResponse | null {
  return (
    state.resources
      .get(kind)
      ?.find(
        (resource) =>
          resource.namespace === namespace && resource.name === name,
      ) ?? null
  );
}

export async function installWorkspaceApiMock(
  page: Page,
  options: InstallWorkspaceApiMockOptions = {},
): Promise<WorkspaceApiState> {
  const state = createWorkspaceApiState();
  state.signedIn = options.signedIn ?? state.signedIn;
  options.mutateState?.(state);
  const overrides = options.overrides ?? [];

  await page.route("**/v1/**", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const { pathname, searchParams } = url;
    const method = request.method();
    const context: WorkspaceApiMockContext = {
      route,
      request,
      url,
      pathname,
      method,
      searchParams,
      state,
      json: (body, status = 200) => jsonResponse(route, body, status),
      text: (body, status = 200, headers = {}) =>
        textResponse(route, body, status, headers),
      apiError: (status, message, details = {}) =>
        apiErrorResponse(route, status, message, details),
    };

    for (const override of overrides) {
      const handled = await override(context);
      if (handled === true) {
        return;
      }
    }

    if (pathname === "/v1/sessions/current" && method === "GET") {
      if (!state.signedIn) {
        await textResponse(route, "unauthorized", 401);
        return;
      }

      await jsonResponse(route, state.session);
      return;
    }

    if (pathname === "/v1/sessions" && method === "POST") {
      state.signedIn = true;
      await jsonResponse(route, state.session);
      return;
    }

    if (pathname === "/v1/companies" && method === "POST") {
      const body = request.postDataJSON() as {
        display_name: string;
        slug: string;
        email: string;
      };
      state.signedIn = true;
      state.company = {
        ...state.company,
        display_name: body.display_name,
        slug: body.slug,
      };
      state.session = {
        ...state.session,
        email: body.email,
      };
      await jsonResponse(route, state.session, 201);
      return;
    }

    if (pathname === "/v1/sessions/current" && method === "DELETE") {
      state.signedIn = false;
      await route.fulfill({ status: 204 });
      return;
    }

    if (pathname === "/v1/companies/current" && method === "GET") {
      await jsonResponse(route, state.company);
      return;
    }

    if (pathname === "/v1/billing/checkout" && method === "POST") {
      const body = request.postDataJSON() as { plan_id: string };
      await jsonResponse(
        route,
        {
          checkout_url: `https://sandbox-api.iyzipay.com/pay-with-hiveplane/${body.plan_id}`,
          token: `${body.plan_id}-token`,
          plan_id: body.plan_id,
        },
        201,
      );
      return;
    }

    if (pathname === "/v1/billing/checkout/finalize" && method === "POST") {
      const body = request.postDataJSON() as { token: string };
      await jsonResponse(route, {
        state: "success",
        plan_id: body.token.replace(/-token$/, ""),
        subscription_status: "ACTIVE",
      });
      return;
    }

    if (pathname === "/v1/clusters/current" && method === "GET") {
      await jsonResponse(route, state.cluster);
      return;
    }

    if (pathname === "/v1/bootstrap/bundle" && method === "POST") {
      const body = request.postDataJSON() as {
        cluster_name: string;
        namespace: string;
        helm_release_name: string;
      };
      state.bootstrapSettings = {
        clusterName: body.cluster_name,
        namespace: body.namespace,
        helmReleaseName: body.helm_release_name,
      };
      state.bootstrapBundle = {
        cluster_id: state.cluster.cluster_id,
        cluster_name: body.cluster_name,
        namespace: body.namespace,
        helm_release_name: body.helm_release_name,
        archive_name: `${body.cluster_name}-bootstrap.tar.gz`,
        chart_directory: "chart",
        values_file_name: "values.yaml",
        install_readme_name: "README.md",
        download_path: `/v1/bootstrap/bundle/download?cluster=${encodeURIComponent(body.cluster_name)}`,
      };
      await jsonResponse(route, state.bootstrapBundle);
      return;
    }

    if (pathname === "/v1/bootstrap/bundle/download" && method === "GET") {
      if (!state.bootstrapBundle) {
        await textResponse(route, "Bundle not generated yet.", 404);
        return;
      }

      await route.fulfill({
        status: 200,
        headers: {
          "content-type": "application/gzip",
          "content-disposition": `attachment; filename="${state.bootstrapBundle.archive_name}"`,
        },
        body: Buffer.from("bootstrap-archive-bytes"),
      });
      return;
    }

    if (pathname === "/v1/manifests/render" && method === "POST") {
      const body = request.postDataJSON() as ManifestRequestPayload;
      const response: RenderManifestResponse = {
        kind: body.kind,
        name: body.name,
        namespace: body.namespace,
        yaml: manifestYaml(body),
      };
      await jsonResponse(route, response);
      return;
    }

    if (pathname === "/v1/tasks/history/recent" && method === "GET") {
      const limit = Number.parseInt(searchParams.get("limit") ?? "3", 10);
      await jsonResponse(route, {
        items: state.recentHistory.items.slice(
          0,
          Number.isFinite(limit) ? limit : 3,
        ),
      });
      return;
    }

    if (
      pathname.startsWith("/v1/tasks/") &&
      pathname.endsWith("/history") &&
      method === "GET"
    ) {
      const parts = pathname.split("/").filter(Boolean);
      const namespace = parts[2];
      const taskName = parts[3];
      const key = `${namespace}/${taskName}`;
      const limit = Number.parseInt(searchParams.get("limit") ?? "10", 10);
      const history = state.taskHistory.get(key) ?? { items: [] };
      await jsonResponse(route, {
        items: history.items.slice(0, Number.isFinite(limit) ? limit : 10),
      });
      return;
    }

    if (pathname === "/v1/audit/events" && method === "GET") {
      const limit = Number.parseInt(searchParams.get("limit") ?? "20", 10);
      const eventType = searchParams.get("eventType") ?? "";
      const actorType = searchParams.get("actorType") ?? "";
      const targetKind = searchParams.get("targetKind") ?? "";
      const filtered = state.auditEvents.items.filter((event) => {
        return (
          (eventType.length === 0 || event.eventType === eventType) &&
          (actorType.length === 0 || event.actorType === actorType) &&
          (targetKind.length === 0 || event.target.kind === targetKind)
        );
      });

      await jsonResponse(route, {
        items: filtered.slice(0, Number.isFinite(limit) ? limit : 20),
      });
      return;
    }

    if (
      pathname.startsWith("/v1/agents/") &&
      (pathname.endsWith("/pause") || pathname.endsWith("/resume")) &&
      method === "POST"
    ) {
      const parts = pathname.split("/").filter(Boolean);
      const action = parts[4];
      await jsonResponse(
        route,
        {
          decisionId:
            action === "pause"
              ? "11111111-1111-4111-8111-111111111111"
              : "22222222-2222-4222-8222-222222222222",
        },
        202,
      );
      return;
    }

    if (pathname === "/v1/agent-tasks/pending-approval" && method === "GET") {
      await jsonResponse(route, { items: [] });
      return;
    }

    if (pathname.startsWith("/v1/agents/") && pathname.endsWith("/quota")) {
      const parts = pathname.split("/").filter(Boolean);
      const namespace = parts[2];
      const agentName = parts[3];
      const key = `${namespace}/${agentName}`;

      if (method === "GET") {
        const quota = state.quotaViews.get(key);
        if (!quota) {
          await textResponse(route, `Missing quota ${key}`, 404);
          return;
        }

        await jsonResponse(route, quota);
        return;
      }

      if (method === "PUT") {
        const body = request.postDataJSON() as {
          budget: AgentQuotaView["budget"];
        };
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
          budget: body.budget,
        };
        state.quotaViews.set(key, next);
        await jsonResponse(route, next);
        return;
      }
    }

    if (pathname === "/v1/companies/current/quota") {
      if (method === "GET") {
        await jsonResponse(route, state.companyQuota);
        return;
      }

      if (method === "PUT") {
        const body = request.postDataJSON() as {
          budget: CompanyQuotaView["budget"];
        };
        state.companyQuota = {
          ...state.companyQuota,
          budget: body.budget,
        };
        await jsonResponse(route, state.companyQuota);
        return;
      }
    }

    if (pathname === "/v1/llm/secret-refs") {
      if (method === "GET") {
        await jsonResponse(route, { items: state.llmSecretRefs });
        return;
      }
    }

    if (pathname.startsWith("/v1/llm/secret-refs/")) {
      const name = decodeURIComponent(pathname.split("/").pop() ?? "");
      if (method === "PUT") {
        const body = request.postDataJSON() as LlmSecretRef;
        state.llmSecretRefs = [
          ...state.llmSecretRefs.filter((item) => item.name !== name),
          body,
        ];
        await jsonResponse(route, body);
        return;
      }
      if (method === "DELETE") {
        state.llmSecretRefs = state.llmSecretRefs.filter(
          (item) => item.name !== name,
        );
        await route.fulfill({ status: 204, body: "" });
        return;
      }
    }

    if (pathname === "/v1/llm/model-profiles") {
      if (method === "GET") {
        await jsonResponse(route, { items: state.modelProfiles });
        return;
      }
    }

    if (pathname.startsWith("/v1/llm/model-profiles/")) {
      const name = decodeURIComponent(pathname.split("/").pop() ?? "");
      if (method === "PUT") {
        const body = request.postDataJSON() as ModelProfile;
        state.modelProfiles = [
          ...state.modelProfiles.filter((item) => item.name !== name),
          body,
        ];
        await jsonResponse(route, body);
        return;
      }
      if (method === "DELETE") {
        state.modelProfiles = state.modelProfiles.filter(
          (item) => item.name !== name,
        );
        await route.fulfill({ status: 204, body: "" });
        return;
      }
    }

    const kind = readKindFromPath(pathname);
    if (kind) {
      const [, , ...rest] = pathname.split("/").filter(Boolean);
      if (rest.length === 0 && method === "GET") {
        const items = state.resources.get(kind) ?? [];
        await jsonResponse(route, {
          items,
        } satisfies DesiredResourceCollectionResponse);
        return;
      }

      if (rest.length === 0 && method === "POST") {
        const body = request.postDataJSON() as {
          namespace: string;
          name: string;
          spec: Record<string, unknown>;
        };
        const created = resourceFixture(
          kind,
          body.namespace,
          body.name,
          body.spec,
          {
            desired_revision: 1,
          },
        );
        updateResourceCollection(state, kind, created);
        await jsonResponse(route, created, 201);
        return;
      }

      if (rest.length === 2) {
        const [namespace, name] = rest;
        const key = resourceDetailKey(kind, namespace, name);
        if (method === "GET") {
          const resource = readResourceDetail(state, kind, namespace, name);
          if (!resource) {
            await textResponse(route, `Missing resource ${key}`, 404);
            return;
          }

          await jsonResponse(route, resource);
          return;
        }

        if (method === "PUT") {
          const body = request.postDataJSON() as {
            spec: Record<string, unknown>;
          };
          const current = readResourceDetail(state, kind, namespace, name);
          const updated = resourceFixture(kind, namespace, name, body.spec, {
            desired_revision: (current?.desired_revision ?? 0) + 1,
            sync_state: "pending",
            last_synced_at: current?.last_synced_at ?? null,
            last_sync_error: null,
          });
          updateResourceCollection(state, kind, updated);
          await jsonResponse(route, updated);
          return;
        }

        if (method === "DELETE") {
          const current = readResourceDetail(state, kind, namespace, name);
          if (!current) {
            await textResponse(route, `Missing resource ${key}`, 404);
            return;
          }

          const deleted = {
            ...current,
            desired_revision: current.desired_revision + 1,
            deleted_at: "2026-04-03T00:09:00Z",
          };
          updateResourceCollection(state, kind, deleted);
          await jsonResponse(route, deleted);
          return;
        }
      }
    }

    throw new Error(`Unhandled API route: ${method} ${pathname}`);
  });

  return state;
}

export async function signInWithUi(
  page: Page,
  options: {
    email?: string;
    password?: string;
  } = {},
): Promise<void> {
  await page.getByLabel("Email").fill(options.email ?? sessionFixture.email);
  await page
    .getByLabel("Password")
    .fill(options.password ?? "example-password-for-test");
  await page.getByRole("button", { name: "Sign in" }).click();
  await page.waitForURL("**/dashboard");
}

export {
  companyFixture,
  clusterFixture,
  sessionFixture,
  bootstrapSettingsFixture,
};
