import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App, workspaceRoutes } from "../app";
import { clearSession } from "../lib/session";
import { workspaceQueryClient } from "../lib/workspace-query-client";
import { manifestPreviewStorageKey } from "../features/resources/resourceRoutes";

const sessionFixture = {
  user_id: "b26f0a3f-1df5-4c34-8997-17e3fcd5b6d2",
  company_id: "78bfad4f-6f6e-4ef1-bcf1-9cb7c7e2fb1b",
  email: "owner@example.com",
};

let activeRoot: ReturnType<typeof createRoot> | null = null;

function createHost() {
  const root = document.createElement("div");
  root.id = "root";
  document.body.appendChild(root);
  activeRoot = createRoot(root);
  return activeRoot;
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

async function waitForSelector(selector: string, attempts = 50): Promise<void> {
  for (let index = 0; index < attempts; index += 1) {
    if (document.querySelector(selector)) {
      return;
    }

    await act(async () => {
      await flush();
    });
  }

  throw new Error(`Timed out waiting for ${selector}`);
}

function setControlValue(
  control: HTMLInputElement | HTMLTextAreaElement,
  value: string,
): void {
  control.value = value;
  control.dispatchEvent(
    new Event("input", { bubbles: true, cancelable: true }),
  );
  control.dispatchEvent(
    new Event("change", { bubbles: true, cancelable: true }),
  );
}

beforeEach(() => {
  clearSession();
  window.sessionStorage.clear();
  window.history.replaceState({}, "", workspaceRoutes.root);
});

afterEach(() => {
  if (activeRoot) {
    act(() => {
      activeRoot!.unmount();
    });
    activeRoot = null;
  }
  workspaceQueryClient.clear();
  vi.unstubAllGlobals();
  document.body.innerHTML = "";
});

describe("workspace routing", () => {
  it("renders the public homepage for unauthenticated visits", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(
        new Response("unauthorized", {
          status: 401,
          headers: { "content-type": "text/plain" },
        }),
      ),
    );

    const root = createHost();

    await act(async () => {
      root.render(<App />);
      await flush();
    });

    expect(window.location.pathname).toBe(workspaceRoutes.root);
    expect(document.querySelector("h1")?.textContent).toContain(
      "Kubernetes-native control",
    );
  });

  it("renders the dashboard shell after session bootstrap", async () => {
    window.history.replaceState({}, "", workspaceRoutes.dashboard);

    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              id: "cccccccc-cccc-cccc-cccc-cccccccccccc",
              display_name: "Acme Control",
              slug: "acme",
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              cluster_id: "dddddddd-dddd-dddd-dddd-dddddddddddd",
              cluster_name: "kind-dev",
              namespace: "hiveplane-system",
              helm_release_name: "hiveplane-dev",
              registered_at: "2026-04-03T00:00:00Z",
              last_heartbeat_at: "2026-04-03T00:01:00Z",
              kubernetes_version: "v1.31.0",
              operator_version: "0.16.0",
              connection_health: "healthy",
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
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
                  recovery: { mode: "operator", detail: "retry" },
                  budget: {
                    tokensUsed: 10,
                    costUsedUsd: 1.25,
                    budgetAction: "allow",
                  },
                  summaryTimestamp: "2026-04-03T00:05:00Z",
                  capturedAt: "2026-04-03T00:05:00Z",
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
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
                  payload: { managedResourceAction: "update" },
                  occurredAt: "2026-04-03T00:06:00Z",
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        ),
    );

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector(".cluster-card h3");

    expect(window.location.pathname).toBe(workspaceRoutes.dashboard);
    expect(document.querySelector("h1")?.textContent).toContain(
      "Control plane dashboard",
    );
    expect(document.querySelector(".cluster-card h3")?.textContent).toContain(
      "kind-dev",
    );
    expect(document.querySelector("code")?.textContent).toContain(
      "78bfad4f-6f6e-4ef1-bcf1-9cb7c7e2fb1b",
    );
  });

  it("renders the bootstrap workspace with persisted defaults", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url =
          typeof input === "string"
            ? input
            : input instanceof Request
              ? input.url
              : input.href;

        if (url.endsWith("/v1/sessions/current")) {
          return Promise.resolve(
            new Response(JSON.stringify(sessionFixture), {
              status: 200,
              headers: { "content-type": "application/json" },
            }),
          );
        }

        if (url.endsWith("/v1/companies/current")) {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                id: "cccccccc-cccc-cccc-cccc-cccccccccccc",
                display_name: "Acme Control",
                slug: "acme",
              }),
              {
                status: 200,
                headers: { "content-type": "application/json" },
              },
            ),
          );
        }

        if (url.endsWith("/v1/clusters/current")) {
          return Promise.resolve(
            new Response(JSON.stringify({ error: "not found" }), {
              status: 404,
              headers: { "content-type": "application/json" },
            }),
          );
        }

        if (url.endsWith("/v1/security/rbac-posture")) {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                install_scope: "cluster-wide",
                cluster_registered: false,
                operator: {
                  install_scope: "cluster-wide",
                  service_account_name: "hiveplane-operator",
                  cluster_role_name: "hiveplane-operator",
                  namespace: null,
                  rules: [],
                },
                agent_runtime: {
                  role_kind: "Role",
                  binding_kind: "RoleBinding",
                  service_account_name_prefix: "hiveplane-agent-",
                  automount_service_account_token: true,
                  rules: [],
                },
                risks: [],
                next_step: "Add live preflight.",
              }),
              {
                status: 200,
                headers: { "content-type": "application/json" },
              },
            ),
          );
        }

        if (url.endsWith("/v1/security/rbac-preflight")) {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                status: "blocked",
                install_scope: "cluster-wide",
                cluster_registered: false,
                namespace: null,
                checks: [],
                summary: "Preflight is blocked until a cluster is registered.",
                next_step: "Register a cluster first.",
                reported_at: null,
              }),
              {
                status: 200,
                headers: { "content-type": "application/json" },
              },
            ),
          );
        }

        return Promise.reject(
          new Error(`Unexpected fetch in bootstrap test: ${url}`),
        );
      }),
    );

    window.history.replaceState({}, "", workspaceRoutes.bootstrap);

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector('input[name="clusterName"]');

    expect(window.location.pathname).toBe(workspaceRoutes.bootstrap);
    expect(document.querySelector("h1")?.textContent).toContain(
      "Bootstrap bundle",
    );
    expect(document.querySelector("nav")?.textContent).not.toContain("Quotas");
    expect(
      (document.querySelector('input[name="clusterName"]') as HTMLInputElement)
        .value,
    ).toBe("acme-cluster");
    expect(
      (document.querySelector('input[name="namespace"]') as HTMLInputElement)
        .value,
    ).toBe("hiveplane");
    expect(
      (
        document.querySelector(
          'input[name="helmReleaseName"]',
        ) as HTMLInputElement
      ).value,
    ).toBe("hiveplane");
    expect(document.body.textContent).toContain("Security posture");
  });

  it("returns to a clean signed-out state after logout", async () => {
    window.history.replaceState({}, "", workspaceRoutes.dashboard);

    const fetchSpy = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify(sessionFixture), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            id: "cccccccc-cccc-cccc-cccc-cccccccccccc",
            display_name: "Acme Control",
            slug: "acme",
          }),
          {
            status: 200,
            headers: { "content-type": "application/json" },
          },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            cluster_id: "dddddddd-dddd-dddd-dddd-dddddddddddd",
            cluster_name: "kind-dev",
            namespace: "hiveplane-system",
            helm_release_name: "hiveplane-dev",
            registered_at: "2026-04-03T00:00:00Z",
            last_heartbeat_at: "2026-04-03T00:01:00Z",
            kubernetes_version: "v1.31.0",
            operator_version: "0.16.0",
            connection_health: "healthy",
          }),
          {
            status: 200,
            headers: { "content-type": "application/json" },
          },
        ),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ items: [] }), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ items: [] }), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      )
      .mockResolvedValue(
        new Response(null, {
          status: 204,
        }),
      );
    vi.stubGlobal("fetch", fetchSpy);

    const root = createHost();

    await act(async () => {
      root.render(<App />);
      await flush();
      await flush();
    });

    const signOutButton = Array.from(document.querySelectorAll("button")).find(
      (button) => button.textContent === "Sign out",
    );

    expect(signOutButton).not.toBeUndefined();

    await act(async () => {
      signOutButton?.dispatchEvent(
        new MouseEvent("click", { bubbles: true, cancelable: true }),
      );
      await flush();
    });

    expect(window.location.pathname).toBe(workspaceRoutes.login);
    expect(document.querySelector("h1")?.textContent).toContain("Sign in");
  });

  it("renders the resource browser on the hosted resource route", async () => {
    clearSession();
    window.history.replaceState({}, "", workspaceRoutes.resources);

    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              items: [
                {
                  kind: "Agent",
                  namespace: "default",
                  name: "assistant",
                  spec: { model: "gpt-5" },
                  desired_revision: 9,
                  sync_state: "applied",
                  last_synced_at: "2026-04-03T00:10:00Z",
                  last_sync_error: null,
                  deleted_at: null,
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        )
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ items: [] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ items: [] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ items: [] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ items: [] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        ),
    );

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector("tbody tr");

    expect(window.location.pathname).toBe(workspaceRoutes.resources);
    expect(document.querySelector("h1")?.textContent).toContain("Resources");
    expect(document.querySelector("tbody tr")?.textContent).toContain(
      "assistant",
    );
  });

  it("renders the resource editor on the hosted create route", async () => {
    clearSession();
    window.history.replaceState(
      {},
      "",
      `${workspaceRoutes.resources}?kind=Agent&mode=create`,
    );

    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValueOnce(
        new Response(JSON.stringify(sessionFixture), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      ),
    );

    const root = createHost();

    await act(async () => {
      root.render(<App />);
      await flush();
    });

    await waitForSelector('select[name="spec.template.image"]');

    expect(document.querySelector("h1")?.textContent).toContain("New Agent");
    expect(document.querySelector("h2")?.textContent).toContain("New Agent");
    expect(
      document.querySelector('select[name="spec.template.image"]'),
    ).not.toBeNull();
  });

  it("renders the manifest preview for a draft resource payload", async () => {
    clearSession();
    window.history.replaceState(
      {},
      "",
      `/manifests?kind=Agent&namespace=default&name=assistant&source=draft`,
    );

    const draftPayload = {
      kind: "Agent",
      mode: "create",
      namespace: "default",
      name: "assistant",
      spec: {
        image: "ghcr.io/hiveplane/assistant:latest",
      },
    };

    window.sessionStorage.setItem(
      manifestPreviewStorageKey({
        kind: "Agent",
        namespace: "default",
        name: "assistant",
      }),
      JSON.stringify(draftPayload),
    );

    const fetchSpy = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify(sessionFixture), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            kind: "Agent",
            name: "assistant",
            namespace: "default",
            yaml: "kind: Agent\nmetadata:\n  name: assistant\n",
          }),
          {
            status: 200,
            headers: { "content-type": "application/json" },
          },
        ),
      );
    vi.stubGlobal("fetch", fetchSpy);

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector(".manifest-code");

    expect(document.querySelector("h1")?.textContent).toContain(
      "Manifest preview",
    );
    expect(document.querySelector(".manifest-code")?.textContent).toContain(
      "kind: Agent",
    );
    expect(fetchSpy).toHaveBeenCalledWith(
      "/v1/manifests/render",
      expect.objectContaining({ method: "POST" }),
    );
  });

  it.skip("loads and updates the quota page from the hosted quota route", async () => {
    clearSession();
    // Quotas page removed — quota management is now in the agent editor sidebar.
    window.history.replaceState({}, "", workspaceRoutes.quotas);

    const agentResource = {
      kind: "Agent",
      namespace: "default",
      name: "agent-a",
      spec: {},
      desired_revision: 7,
      sync_state: "applied",
      last_synced_at: "2026-04-03T00:05:00Z",
      last_sync_error: null,
      deleted_at: null,
    };

    const quotaView = {
      agent: {
        namespace: "default",
        agentName: "agent-a",
      },
      desiredRevision: 8,
      budget: {
        maxTokensPerHour: 12000,
        maxCostPerDay: 50,
        action: "pause",
        allowedModels: ["gpt-5"],
      },
      runtime: {
        currentTokens: 3200,
        currentCostUsd: 12.5,
        budgetStatus: "ok",
        enforcementAction: null,
        enforcementReason: null,
        sourceKind: "runtime-status",
        sourceRef: "report-12",
        capturedAt: "2026-04-03T00:07:00Z",
      },
    };

    const updatedView = {
      ...quotaView,
      desiredRevision: 9,
      budget: {
        ...quotaView.budget,
        maxTokensPerHour: 14000,
      },
    };

    const fetchSpy = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const rawUrl = input instanceof Request ? input.url : String(input);
      const url = new URL(rawUrl, "http://localhost");
      if (url.pathname === "/v1/sessions/current") {
        return Promise.resolve(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        );
      }
      if (url.pathname === "/v1/agents") {
        return Promise.resolve(
          new Response(JSON.stringify({ items: [agentResource] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        );
      }
      if (url.pathname === "/v1/agent-tasks") {
        return Promise.resolve(
          new Response(JSON.stringify({ items: [] }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        );
      }
      if (
        url.pathname === "/v1/agents/default/agent-a/quota" &&
        init?.method === "PUT"
      ) {
        return Promise.resolve(
          new Response(JSON.stringify(updatedView), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        );
      }
      if (url.pathname === "/v1/agents/default/agent-a/quota") {
        return Promise.resolve(
          new Response(JSON.stringify(quotaView), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        );
      }

      return Promise.resolve(new Response("not found", { status: 404 }));
    });
    vi.stubGlobal("fetch", fetchSpy);

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector(".agent-option");

    await act(async () => {
      (document.querySelector(".agent-option") as HTMLButtonElement).click();
      await flush();
      await flush();
      await flush();
    });

    await waitForSelector(".quota-detail-grid");

    expect(document.querySelector("h1")?.textContent).toContain("Agent quotas");
    expect(document.querySelector(".quota-summary h3")?.textContent).toContain(
      "default/agent-a",
    );
    expect(
      document.querySelector(".quota-detail-card h3")?.textContent,
    ).toContain("8");
    expect(document.body.textContent).toContain("$12.50 / $50.00");

    const tokensInput = document.querySelector(
      'input[name="maxTokensPerHour"]',
    ) as HTMLInputElement;

    await act(async () => {
      setControlValue(tokensInput, "14000");
      tokensInput
        .closest("form")
        ?.dispatchEvent(
          new Event("submit", { bubbles: true, cancelable: true }),
        );
      await flush();
      await flush();
    });

    expect(fetchSpy).toHaveBeenCalledWith(
      "/v1/agents/default/agent-a/quota",
      expect.objectContaining({ method: "PUT" }),
    );
    expect(document.body.textContent).toContain(
      "Saved budget for default/agent-a",
    );
  });

  it("renders the history page on the hosted history route", async () => {
    clearSession();
    window.history.replaceState({}, "", workspaceRoutes.history);

    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              items: [
                {
                  task: {
                    namespace: "default",
                    agentName: "agent-a",
                    taskName: "task-a",
                    historyRef: "run-2",
                    attempt: 2,
                  },
                  approvalDecisionId: "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                  lastRunCostUsd: 2.75,
                  lastRunDurationSecs: 82,
                  runCount: 4,
                  recovery: { mode: "operator", detail: "retry" },
                  budget: {
                    tokensUsed: 20,
                    costUsedUsd: 2.75,
                    budgetAction: "throttle",
                  },
                  summaryTimestamp: "2026-04-03T00:08:00Z",
                  capturedAt: "2026-04-03T00:08:00Z",
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        ),
    );

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector(".history-table");

    expect(window.location.pathname).toBe(workspaceRoutes.history);
    expect(document.querySelector("h1")?.textContent).toContain("History");
    expect(document.querySelector(".history-table")?.textContent).toContain(
      "task-a",
    );
    expect(document.querySelector(".history-table")?.textContent).toContain(
      "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
    );
  });

  it("renders the audit page on the hosted audit route", async () => {
    clearSession();
    window.history.replaceState({}, "", workspaceRoutes.audit);

    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              items: [
                {
                  actorType: "owner",
                  actorId: "owner-1",
                  eventType: "runtime.task_enforcement",
                  outcome: "succeeded",
                  target: {
                    kind: "AgentTask",
                    namespace: "default",
                    name: "task-a",
                  },
                  payload: {
                    approvalDecisionId:
                      "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                  },
                  occurredAt: "2026-04-03T00:09:00Z",
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        ),
    );

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector(".audit-event-card");

    expect(window.location.pathname).toBe(workspaceRoutes.audit);
    expect(document.querySelector("h1")?.textContent).toContain("Audit log");
    expect(document.querySelector(".audit-event-card")?.textContent).toContain(
      "runtime.task_enforcement",
    );
    expect(document.querySelector(".audit-event-card")?.textContent).toContain(
      "AgentTask",
    );
    expect(document.querySelector(".audit-event-card")?.textContent).toContain(
      "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
    );
  });

  it("renders the approvals page on the hosted pending-approval route", async () => {
    clearSession();
    window.history.replaceState({}, "", workspaceRoutes.approvals);

    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(sessionFixture), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
        )
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              items: [
                {
                  clusterId: "dddddddd-dddd-dddd-dddd-dddddddddddd",
                  namespace: "default",
                  name: "task-a",
                  agentRef: "agent-a",
                  promptInitiator: "platform@example.com",
                  approvers: ["owner@example.com"],
                  timeout: "30m",
                  promptPreview: "Deploy the updated policy bundle.",
                  requestedAt: "2026-04-03T00:09:00Z",
                  reportedAt: "2026-04-03T00:10:00Z",
                },
              ],
            }),
            {
              status: 200,
              headers: { "content-type": "application/json" },
            },
          ),
        ),
    );

    const root = createHost();

    act(() => {
      root.render(<App />);
    });

    await waitForSelector("textarea");

    expect(window.location.pathname).toBe(workspaceRoutes.approvals);
    expect(document.querySelector("h1")?.textContent).toContain("Approvals");
    expect(document.body.textContent).toContain("Initiated by platform@example.com");
    expect(document.body.textContent).toContain(
      "Deploy the updated policy bundle.",
    );
    expect(document.body.textContent).toContain("owner@example.com");
  });
});
