import { expect, type Locator, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import {
  type DesiredResourceResponse,
  type ManagedResourceKindName,
} from "../../../src/features/resources/resourceQueries";
import {
  resourceFixture,
  type WorkspaceApiMockContext,
  type WorkspaceApiState,
} from "../../helpers";
import {
  defaultSpec,
  emptyResourceKind,
  fillResourceDraft,
  markResourceAsDeleted,
  markResourceAsFailed,
  mutateExistingResourceDraft,
  openSignedInRoute,
  previewResourceForm,
  selectResourceKind,
  submitResourceForm,
  validationError,
} from "../mock-runtime";
import {
  descriptor,
  exactRoute,
  existingResourceName,
  readManagedResourceKindParam,
} from "./shared";

type ResourceWriteRequest = {
  namespace: string;
  name: string;
  spec: Record<string, unknown>;
  kind?: ManagedResourceKindName;
  mode?: "create" | "edit";
};

function deferredPromise() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });

  return { promise, resolve };
}

function resourceSubmitButton(page: Page): Locator {
  return page.locator(".resource-editor-actions .primary-button");
}

function resourcePreviewButton(page: Page): Locator {
  return page.getByRole("button", { name: "Preview manifest" });
}

function resourceNameField(page: Page): Locator {
  return page.locator('input[name="name"]');
}

function resourceTable(page: Page): Locator {
  return page.getByRole("table");
}

function resourceRows(page: Page): Locator {
  return resourceTable(page).locator("tbody tr");
}

function resourceRow(page: Page, name: string): Locator {
  return resourceRows(page).filter({ hasText: name }).first();
}

function toolbarCountLabel(
  kind: ManagedResourceKindName,
  count: number,
): string {
  return `${count} ${kind === "Agent" ? "agent" : "task"}${count === 1 ? "" : "s"}`;
}

async function expectGeneratedTaskNotice(page: Page): Promise<void> {
  await expect(
    page.getByRole("heading", {
      name: "AgentTasks are created by Agents.",
      exact: true,
    }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Back to resources" }),
  ).toBeVisible();
}

function editableFieldForKind(
  page: Page,
  kind: ManagedResourceKindName,
): Locator {
  switch (kind) {
    case "Agent":
      return page.getByLabel("Image");
    case "AgentTask":
      return page.getByLabel("Prompt");
  }
}

function draftName(kind: ManagedResourceKindName, prefix: string): string {
  return `${prefix}-${kind.toLowerCase()}`;
}

function longDraftName(kind: ManagedResourceKindName): string {
  const prefix = `${kind.toLowerCase()}-`;
  return `${prefix}${"x".repeat(63 - prefix.length)}`;
}

async function setResourceIdentity(
  page: Page,
  namespace: string,
  name: string,
): Promise<void> {
  await page.getByLabel("Namespace").fill(namespace);
  await resourceNameField(page).fill(name);
}

async function fillMinimumResourceDraft(
  page: Page,
  kind: ManagedResourceKindName,
  namespace = "default",
  name = draftName(kind, "minimum"),
): Promise<{ namespace: string; name: string }> {
  await setResourceIdentity(page, namespace, name);

  switch (kind) {
    case "Agent":
      await page
        .getByLabel("Image")
        .selectOption("ghcr.io/hiveplane/echo-agent:latest");
      break;
    case "AgentTask":
      await page.getByLabel("Agent ref").selectOption("assistant-agent");
      await page.getByLabel("Prompt").fill("Run a short summarization.");
      break;
  }

  return { namespace, name };
}

async function fillCompleteResourceDraft(
  page: Page,
  kind: ManagedResourceKindName,
  namespace = "default",
  name = draftName(kind, "complete"),
): Promise<{ namespace: string; name: string }> {
  await setResourceIdentity(page, namespace, name);

  switch (kind) {
    case "Agent":
      await page
        .getByLabel("Image")
        .selectOption("ghcr.io/hiveplane/codex-agent:latest");
      await page
        .getByRole("combobox", { name: "Runtime", exact: true })
        .selectOption("node");
      await page.getByLabel("Runtime class").fill("gvisor");
      await page
        .getByLabel("Seccomp profile path")
        .fill("profiles/codex-agent.json");
      await page
        .getByRole("combobox", { name: "Model provider", exact: true })
        .selectOption("openai");
      await page.getByLabel("Model name").fill("gpt-5.1-mini");
      await page
        .getByLabel("Model secret ref")
        .selectOption("openai-credentials");
      await page.getByText("Advanced container resources").click();
      await page.getByLabel("Resource limits JSON").fill(
        JSON.stringify(
          {
            cpu: "2",
            memory: "4Gi",
          },
          null,
          2,
        ),
      );
      await page.getByLabel("Resource requests JSON").fill(
        JSON.stringify(
          {
            cpu: "500m",
            memory: "1Gi",
          },
          null,
          2,
        ),
      );
      await page.getByLabel("Sandbox level").selectOption("strict");
      await page
        .getByLabel("Allowed provider paths")
        .fill("v1/chat/completions\nv1/responses");
      break;
    case "AgentTask":
      await page.getByLabel("Agent ref").selectOption("assistant-agent");
      await page
        .getByLabel("Prompt")
        .fill("Summarize the run, attach context, and notify the operator.");
      await page.getByLabel("ConfigMap ref").fill("default/task-inputs");
      await page.getByLabel("Timeout").fill("30m");
      await page.getByLabel("Retries").fill("3");
      await page.getByLabel("Output type").selectOption("webhook");
      await page
        .getByLabel("Output target")
        .fill("https://hooks.example.invalid/task-complete");
      break;
  }

  return { namespace, name };
}

function expectMinimumCreatePayload(
  kind: ManagedResourceKindName,
  body: ResourceWriteRequest,
  namespace: string,
  name: string,
): void {
  const spec = body.spec;
  expect(body.namespace).toBe(namespace);
  expect(body.name).toBe(name);

  switch (kind) {
    case "Agent":
      expect(spec).toMatchObject({
        template: {
          image: "ghcr.io/hiveplane/echo-agent:latest",
          resources: {
            limits: {},
            requests: {},
          },
        },
      });
      expect(spec.template).not.toHaveProperty("model");
      expect(spec.template).not.toHaveProperty("securityContext");
      break;
    case "AgentTask":
      expect(spec).toMatchObject({
        agentRef: "assistant-agent",
        input: {
          prompt: "Run a short summarization.",
        },
      });
      expect(spec).not.toHaveProperty("output");
      break;
  }
}

function expectCompleteCreatePayload(
  kind: ManagedResourceKindName,
  body: ResourceWriteRequest,
  namespace: string,
  name: string,
): void {
  const spec = body.spec;
  expect(body.namespace).toBe(namespace);
  expect(body.name).toBe(name);

  switch (kind) {
    case "Agent":
      expect(spec).toMatchObject({
        template: {
          image: "ghcr.io/hiveplane/codex-agent:latest",
          runtime: "node",
          model: {
            provider: "openai",
            name: "gpt-5.1-mini",
            secretRef: "openai-credentials",
          },
          resources: {
            limits: {
              cpu: "2",
              memory: "4Gi",
            },
            requests: {
              cpu: "500m",
              memory: "1Gi",
            },
          },
          securityContext: {
            sandboxLevel: "strict",
            allowedEndpoints: ["v1/chat/completions", "v1/responses"],
            runtimeClass: "gvisor",
            seccompProfileLocalhostPath: "profiles/codex-agent.json",
          },
        },
      });
      break;
    case "AgentTask":
      expect(spec).toMatchObject({
        agentRef: "assistant-agent",
        input: {
          prompt: "Summarize the run, attach context, and notify the operator.",
          configMapRef: "default/task-inputs",
        },
        timeout: "30m",
        retries: 3,
        output: {
          type: "webhook",
          target: "https://hooks.example.invalid/task-complete",
        },
      });
      break;
  }
}

async function expectEditorIdentityLoaded(
  page: Page,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): Promise<void> {
  await expect(
    page.getByRole("heading", { name: `${namespace}/${name}`, exact: true }),
  ).toBeVisible();
  const url = new URL(page.url());
  expect(url.pathname).toBe("/resources");
  expect(url.searchParams.get("kind")).toBe(kind);
  expect(url.searchParams.get("mode")).toBe("edit");
  expect(url.searchParams.get("namespace")).toBe(namespace);
  expect(url.searchParams.get("name")).toBe(name);
  await expect(page.locator('input[name="namespace"]')).toHaveValue(namespace);
  await expect(resourceNameField(page)).toHaveValue(name);
}

async function expectMinimumDraftPersisted(
  page: Page,
  kind: ManagedResourceKindName,
): Promise<void> {
  switch (kind) {
    case "Agent":
      await expect(page.getByLabel("Image")).toHaveValue(
        "ghcr.io/hiveplane/echo-agent:latest",
      );
      await expect(page.getByLabel("Model provider")).toHaveValue("");
      return;
    case "AgentTask":
      await expect(page.getByLabel("Agent ref")).toHaveValue("assistant-agent");
      await expect(page.getByLabel("Prompt")).toHaveValue(
        "Run a short summarization.",
      );
      await expect(page.getByLabel("ConfigMap ref")).toHaveValue("");
      return;
  }
}

async function expectCompleteDraftPersisted(
  page: Page,
  kind: ManagedResourceKindName,
): Promise<void> {
  switch (kind) {
    case "Agent":
      await expect(page.getByLabel("Model secret ref")).toHaveValue(
        "openai-credentials",
      );
      await expect(page.getByLabel("Runtime class")).toHaveValue("gvisor");
      await expect(page.getByLabel("Allowed provider paths")).toHaveValue(
        "v1/chat/completions\nv1/responses",
      );
      return;
    case "AgentTask":
      await expect(page.getByLabel("ConfigMap ref")).toHaveValue(
        "default/task-inputs",
      );
      await expect(page.getByLabel("Output type")).toHaveValue("webhook");
      await expect(page.getByLabel("Output target")).toHaveValue(
        "https://hooks.example.invalid/task-complete",
      );
      return;
  }
}

function readResource(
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

function upsertResource(
  state: WorkspaceApiState,
  resource: DesiredResourceResponse,
): void {
  const items = state.resources.get(resource.kind) ?? [];
  const index = items.findIndex(
    (entry) =>
      entry.namespace === resource.namespace && entry.name === resource.name,
  );

  if (index === -1) {
    state.resources.set(resource.kind, [...items, resource]);
    return;
  }

  const next = [...items];
  next[index] = resource;
  state.resources.set(resource.kind, next);
}

async function fulfillCreatedResource(
  context: WorkspaceApiMockContext,
  kind: ManagedResourceKindName,
): Promise<void> {
  const body = context.request.postDataJSON() as ResourceWriteRequest;
  const created = resourceFixture(kind, body.namespace, body.name, body.spec, {
    desired_revision: 1,
  });
  upsertResource(context.state, created);
  await context.json(created, 201);
}

async function fulfillUpdatedResource(
  context: WorkspaceApiMockContext,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): Promise<void> {
  const body = context.request.postDataJSON() as ResourceWriteRequest;
  const current = readResource(context.state, kind, namespace, name);
  const updated = resourceFixture(kind, namespace, name, body.spec, {
    desired_revision: (current?.desired_revision ?? 0) + 1,
    sync_state: "pending",
    last_synced_at: current?.last_synced_at ?? null,
    last_sync_error: null,
  });
  upsertResource(context.state, updated);
  await context.json(updated);
}

function setResourceCount(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
  count: number,
): void {
  const items = Array.from({ length: count }, (_, index) =>
    resourceFixture(
      kind,
      "default",
      index === 0
        ? existingResourceName(kind)
        : `${kind.toLowerCase()}-extra-${index}`,
      defaultSpec(kind),
      { desired_revision: index + 1 },
    ),
  );
  state.resources.set(kind, items);
}

export async function executeResourceScenario(
  page: Page,
  scenario: MockScenario<"resources">,
): Promise<void> {
  switch (scenario.template) {
    case "resources-kind-switch-resets-editor": {
      await openSignedInRoute(page, "/resources");
      await selectResourceKind(page, "Agent");
      await expect(resourceTable(page)).toBeVisible();
      await expect(resourceRow(page, "assistant-agent")).toBeVisible();
      await selectResourceKind(page, "AgentTask");
      await expect(resourceRow(page, "task-a")).toBeVisible();
      return;
    }
    case "resources-index-default-kind": {
      await openSignedInRoute(page, "/resources");
      await expect(
        page.getByRole("button", { name: /^Agents\s+1$/ }),
      ).toBeVisible();
      await expect(page.getByText("New Agent")).toBeVisible();
      await expect(resourceTable(page)).toBeVisible();
      return;
    }
  }

  const kind = readManagedResourceKindParam(scenario.params, "kind");
  const selectedDescriptor = descriptor(kind);
  const name = existingResourceName(kind);
  const manifestHeading = `${kind} default/${name}`;
  const collectionPath = selectedDescriptor.path;
  const detailPath = `${collectionPath}/default/${name}`;

  switch (scenario.template) {
    case "resource-list": {
      await openSignedInRoute(page, "/resources");
      await selectResourceKind(page, kind);
      await expect(resourceTable(page)).toBeVisible();
      await expect(
        page.getByText(selectedDescriptor.label, { exact: true }),
      ).toBeVisible();
      await expect(resourceRow(page, name)).toBeVisible();
      return;
    }
    case "resource-empty": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          emptyResourceKind(state, kind);
        },
      });
      await selectResourceKind(page, kind);
      await expect(
        page.getByText(kind === "Agent" ? "No agents yet." : "No tasks yet."),
      ).toBeVisible();
      return;
    }
    case "resource-error": {
      await openSignedInRoute(page, "/resources", {
        overrides: [
          exactRoute("GET", `/v1${collectionPath}`, async (context) => {
            await context.apiError(500, "Resource list failed.");
          }),
        ],
      });
      await selectResourceKind(page, kind);
      await expect(page.getByText("Resource list failed.")).toBeVisible();
      return;
    }
    case "resource-failed-sync": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          markResourceAsFailed(state, kind);
        },
      });
      await selectResourceKind(page, kind);
      await expect(
        resourceRow(page, name).getByText("Failed", { exact: true }),
      ).toBeVisible();
      return;
    }
    case "resource-deleted": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          markResourceAsDeleted(state, kind);
        },
      });
      await selectResourceKind(page, kind);
      await expect(
        resourceRow(page, name).getByText("Deleted", { exact: true }),
      ).toBeVisible();
      return;
    }
    case "resource-edit-load": {
      await openSignedInRoute(page, scenario.route);
      await expect(
        page.getByRole("heading", { name: "default/" + name, exact: true }),
      ).toBeVisible();
      return;
    }
    case "resource-edit-missing": {
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("GET", `/v1${detailPath}`, async (context) => {
            await context.text(`Missing resource ${kind}:default/${name}`, 404);
          }),
        ],
      });
      await expect(
        page.getByText(`Missing resource ${kind}:default/${name}`),
      ).toBeVisible();
      return;
    }
    case "resource-preview-saved": {
      await openSignedInRoute(page, scenario.route);
      await expect(
        page.getByRole("heading", { name: manifestHeading }),
      ).toBeVisible();
      const download = page.waitForEvent("download");
      await page.getByRole("button", { name: "Download YAML" }).click();
      expect((await download).suggestedFilename()).toBe(
        `${kind.toLowerCase()}-default-${name}.yaml`,
      );
      return;
    }
    case "resource-preview-draft": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const draftName = await fillResourceDraft(page, kind);
      await previewResourceForm(page);
      await expect(page).toHaveURL(new RegExp(`/manifests\\?kind=${kind}`));
      await expect(
        page.getByRole("heading", {
          name: `${kind} default/${draftName}`,
        }),
      ).toBeVisible();
      await page.getByRole("button", { name: "Return to workspace" }).click();
      await expect(page).toHaveURL(
        new RegExp(`/resources\\?kind=${kind}&mode=create`),
      );
      return;
    }
    case "resource-create-success": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const draftName = await fillResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(
        page.getByText(`Created ${kind} default/${draftName}.`),
      ).toBeVisible();
      await expect(page).toHaveURL(
        new RegExp(
          `/resources\\?kind=${kind}&mode=edit&namespace=default&name=${draftName}`,
        ),
      );
      return;
    }
    case "resource-create-validation": {
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("POST", `/v1${collectionPath}`, async (context) => {
            await context.apiError(
              422,
              `Invalid ${kind} resource.`,
              validationError(
                "spec",
                "Hosted validation rejected this resource.",
              ),
            );
          }),
        ],
      });
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await fillResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(page.locator(".resource-editor-feedback")).toContainText(
        `Invalid ${kind} resource.`,
      );
      await expect(page.locator(".resource-editor-feedback")).toContainText(
        "spec: Hosted validation rejected this resource.",
      );
      return;
    }
    case "resource-edit-save": {
      await openSignedInRoute(page, scenario.route);
      await mutateExistingResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(
        page.getByText(`Saved ${kind} default/${name}.`),
      ).toBeVisible();
      return;
    }
    case "resource-local-identity-validation": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await submitResourceForm(page);
      await expect(
        page.getByText("Namespace must not be empty."),
      ).toBeVisible();
      return;
    }
    case "resource-deep-link-create": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await expect(
        page.getByRole("heading", {
          level: 2,
          name: new RegExp(`^New ${kind}$`),
        }),
      ).toBeVisible();
      return;
    }
    case "resource-create-conflict": {
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("POST", `/v1${collectionPath}`, async (context) => {
            await context.apiError(409, `${kind} already exists.`);
          }),
        ],
      });
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await fillResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(page.locator(".resource-editor-feedback")).toContainText(
        `${kind} already exists.`,
      );
      return;
    }
    case "resource-network-abort-create": {
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("POST", `/v1${collectionPath}`, async (context) => {
            await context.route.abort("connectionfailed");
          }),
        ],
      });
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await fillResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(page.locator(".resource-editor-feedback")).toBeVisible();
      return;
    }
    case "resource-network-abort-save": {
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("PUT", `/v1${detailPath}`, async (context) => {
            await context.route.abort("connectionfailed");
          }),
        ],
      });
      await mutateExistingResourceDraft(page, kind);
      await submitResourceForm(page);
      await expect(page.locator(".resource-editor-feedback")).toBeVisible();
      return;
    }
    case "resource-pending-sync": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          state.resources.set(kind, [
            resourceFixture(kind, "default", name, defaultSpec(kind), {
              sync_state: "pending",
              last_synced_at: null,
            }),
          ]);
        },
      });
      await selectResourceKind(page, kind);
      await expect(
        resourceRow(page, name).getByText("Pending", { exact: true }),
      ).toBeVisible();
      return;
    }
    case "resource-multiple-list": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          const existing = state.resources.get(kind) ?? [];
          state.resources.set(kind, [
            ...existing,
            resourceFixture(
              kind,
              "default",
              `${kind.toLowerCase()}-extra-1`,
              defaultSpec(kind),
            ),
            resourceFixture(
              kind,
              "default",
              `${kind.toLowerCase()}-extra-2`,
              defaultSpec(kind),
            ),
          ]);
        },
      });
      await selectResourceKind(page, kind);
      await expect(resourceRows(page)).toHaveCount(3);
      return;
    }
    case "resource-edit-readonly-identity": {
      await openSignedInRoute(page, scenario.route);
      await expect(page.locator('input[name="namespace"]')).toBeDisabled();
      await expect(page.locator('input[name="name"]')).toBeDisabled();
      return;
    }
    case "resource-double-submit": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const draftName = await fillResourceDraft(page, kind);
      const submitButton = page.locator(
        ".resource-editor-actions .primary-button",
      );
      await submitButton.click();
      await submitButton.click();
      await expect(page).toHaveURL(
        new RegExp(
          `/resources\\?kind=${kind}&mode=edit&namespace=default&name=${draftName}`,
        ),
      );
      await expectEditorIdentityLoaded(page, kind, "default", draftName);
      return;
    }
    case "resource-create-minimum": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const identity = await fillMinimumResourceDraft(page, kind);
      const createRequest = page.waitForRequest(
        (request) =>
          request.method() === "POST" &&
          new URL(request.url()).pathname === `/v1${collectionPath}`,
      );
      await submitResourceForm(page);
      const request = await createRequest;
      const body = request.postDataJSON() as ResourceWriteRequest;
      expectMinimumCreatePayload(kind, body, identity.namespace, identity.name);
      await expect(
        page.getByText(
          `Created ${kind} ${identity.namespace}/${identity.name}.`,
        ),
      ).toBeVisible();
      await expectEditorIdentityLoaded(
        page,
        kind,
        identity.namespace,
        identity.name,
      );
      await expectMinimumDraftPersisted(page, kind);
      return;
    }
    case "resource-create-all-optionals": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const identity = await fillCompleteResourceDraft(page, kind);
      const createRequest = page.waitForRequest(
        (request) =>
          request.method() === "POST" &&
          new URL(request.url()).pathname === `/v1${collectionPath}`,
      );
      await submitResourceForm(page);
      const request = await createRequest;
      const body = request.postDataJSON() as ResourceWriteRequest;
      expectCompleteCreatePayload(
        kind,
        body,
        identity.namespace,
        identity.name,
      );
      await expect(
        page.getByText(
          `Created ${kind} ${identity.namespace}/${identity.name}.`,
        ),
      ).toBeVisible();
      await expectEditorIdentityLoaded(
        page,
        kind,
        identity.namespace,
        identity.name,
      );
      await expectCompleteDraftPersisted(page, kind);
      return;
    }
    case "resource-create-long-name": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const name = longDraftName(kind);
      await fillResourceDraft(page, kind, name);
      const createRequest = page.waitForRequest(
        (request) =>
          request.method() === "POST" &&
          new URL(request.url()).pathname === `/v1${collectionPath}`,
      );
      await submitResourceForm(page);
      const request = await createRequest;
      const body = request.postDataJSON() as ResourceWriteRequest;
      expect(body.namespace).toBe("default");
      expect(body.name).toBe(name);
      await expect(
        page.getByText(`Created ${kind} default/${name}.`),
      ).toBeVisible();
      await expectEditorIdentityLoaded(page, kind, "default", name);
      return;
    }
    case "resource-create-hyphenated-namespace": {
      const namespace = "team-alpha-beta";
      const name = draftName(kind, "namespace");
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      await fillResourceDraft(page, kind, name);
      await page.getByLabel("Namespace").fill(namespace);
      const createRequest = page.waitForRequest(
        (request) =>
          request.method() === "POST" &&
          new URL(request.url()).pathname === `/v1${collectionPath}`,
      );
      await submitResourceForm(page);
      const request = await createRequest;
      const body = request.postDataJSON() as ResourceWriteRequest;
      expect(body.namespace).toBe(namespace);
      expect(body.name).toBe(name);
      await expect(
        page.getByText(`Created ${kind} ${namespace}/${name}.`),
      ).toBeVisible();
      await expectEditorIdentityLoaded(page, kind, namespace, name);
      return;
    }
    case "resource-preview-complex-draft": {
      await openSignedInRoute(page, scenario.route);
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const identity = await fillCompleteResourceDraft(
        page,
        kind,
        "default",
        draftName(kind, "preview"),
      );
      const previewRequest = page.waitForRequest(
        (request) =>
          request.method() === "POST" &&
          new URL(request.url()).pathname === "/v1/manifests/render",
      );
      await previewResourceForm(page);
      const request = await previewRequest;
      const body = request.postDataJSON() as ResourceWriteRequest;
      expectCompleteCreatePayload(
        kind,
        body,
        identity.namespace,
        identity.name,
      );
      await expect(page).toHaveURL(new RegExp(`/manifests\\?kind=${kind}`));
      await expect(
        page.getByRole("heading", {
          name: `${kind} ${identity.namespace}/${identity.name}`,
        }),
      ).toBeVisible();
      await expect(
        page.getByText(`fieldCount: ${Object.keys(body.spec).length}`),
      ).toBeVisible();
      await expect(
        page.locator(".manifest-toolbar .workspace-badge"),
      ).toHaveText("Draft");
      return;
    }
    case "resource-collection-count-badge": {
      await openSignedInRoute(page, "/resources", {
        mutateState: (state) => {
          setResourceCount(state, kind, 4);
        },
      });
      await selectResourceKind(page, kind);
      const kindCard = page.getByRole("button", {
        name: new RegExp(selectedDescriptor.label, "i"),
      });
      await expect(kindCard).toContainText("4");
      await expect(
        page.getByText(toolbarCountLabel(kind, 4), { exact: true }),
      ).toBeVisible();
      await expect(resourceRows(page)).toHaveCount(4);
      return;
    }
    case "resource-create-loading-state": {
      const pendingCreate = deferredPromise();
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("POST", `/v1${collectionPath}`, async (context) => {
            await pendingCreate.promise;
            await fulfillCreatedResource(context, kind);
          }),
        ],
      });
      if (kind === "AgentTask") {
        await expectGeneratedTaskNotice(page);
        return;
      }
      const name = await fillResourceDraft(page, kind);
      const submitButton = resourceSubmitButton(page);
      await submitResourceForm(page);
      await expect(submitButton).toHaveText("Saving...");
      await expect(submitButton).toBeDisabled();
      await expect(page.getByLabel("Namespace")).toBeDisabled();
      await expect(resourcePreviewButton(page)).toBeDisabled();
      pendingCreate.resolve();
      await expect(
        page.getByText(`Created ${kind} default/${name}.`),
      ).toBeVisible();
      await expectEditorIdentityLoaded(page, kind, "default", name);
      return;
    }
    case "resource-save-loading-state": {
      const pendingSave = deferredPromise();
      await openSignedInRoute(page, scenario.route, {
        overrides: [
          exactRoute("PUT", `/v1${detailPath}`, async (context) => {
            await pendingSave.promise;
            await fulfillUpdatedResource(context, kind, "default", name);
          }),
        ],
      });
      await mutateExistingResourceDraft(page, kind);
      const submitButton = resourceSubmitButton(page);
      await submitResourceForm(page);
      await expect(submitButton).toHaveText("Saving...");
      await expect(submitButton).toBeDisabled();
      await expect(editableFieldForKind(page, kind)).toBeDisabled();
      await expect(resourcePreviewButton(page)).toBeDisabled();
      pendingSave.resolve();
      await expect(
        page.getByText(`Saved ${kind} default/${name}.`),
      ).toBeVisible();
      return;
    }
    case "resources-kind-switch-resets-editor": {
      await openSignedInRoute(page, "/resources");
      await selectResourceKind(page, "Agent");
      await expect(resourceRow(page, "assistant-agent")).toBeVisible();
      await selectResourceKind(page, "AgentTask");
      await expect(resourceRow(page, "task-a")).toBeVisible();
      return;
    }
    case "resources-index-default-kind": {
      await openSignedInRoute(page, "/resources");
      await expect(
        page.getByRole("button", { name: /^Agents\s+1$/ }),
      ).toBeVisible();
      await expect(page.getByText("New Agent")).toBeVisible();
      await expect(resourceTable(page)).toBeVisible();
      return;
    }
  }

  throw new Error(`Unhandled resource scenario template: ${scenario.template}`);
}
