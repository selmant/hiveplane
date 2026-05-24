import { expect, type Page } from "@playwright/test";
import type { AnyScenario, ScenarioViewport } from "../catalog/scenarios.mjs";

import {
  apiErrorResponse,
  installWorkspaceApiMock,
  resourceFixture,
  type InstallWorkspaceApiMockOptions,
  type WorkspaceApiState,
} from "../helpers";
import {
  resourceKindDescriptor,
  type ManagedResourceKindName,
} from "../../src/features/resources/resourceQueries";

const viewportSizes = {
  desktop: { width: 1440, height: 1024 },
  mobile: { width: 390, height: 844 },
} as const;

export function buildScenarioTitle(
  scenario: Pick<AnyScenario, "id" | "tier" | "title">,
): string {
  return `@${scenario.tier} ${scenario.id} ${scenario.title}`;
}

export async function applyScenarioViewport(
  page: Page,
  viewport: ScenarioViewport,
): Promise<void> {
  const size =
    viewport === "mobile" ? viewportSizes.mobile : viewportSizes.desktop;
  await page.setViewportSize(size);
}

export async function openSignedInRoute(
  page: Page,
  route: string,
  options: InstallWorkspaceApiMockOptions = {},
): Promise<WorkspaceApiState> {
  const state = await installWorkspaceApiMock(page, {
    signedIn: true,
    ...options,
  });
  await page.goto(route);
  return state;
}

export async function openSignedOutRoute(
  page: Page,
  route: string,
  options: InstallWorkspaceApiMockOptions = {},
): Promise<WorkspaceApiState> {
  const state = await installWorkspaceApiMock(page, {
    signedIn: false,
    ...options,
  });
  await page.goto(route);
  return state;
}

export function kindDescriptor(kind: ManagedResourceKindName) {
  return resourceKindDescriptor(kind);
}

export async function selectResourceKind(
  page: Page,
  kind: ManagedResourceKindName,
): Promise<void> {
  const descriptor = kindDescriptor(kind);
  await page
    .getByRole("button", { name: new RegExp(descriptor.label, "i") })
    .first()
    .click();
}

function resourceNameField(page: Page) {
  return page.locator('input[name="name"]');
}

export function draftResourceName(kind: ManagedResourceKindName): string {
  return `generated-${kind.toLowerCase()}-one`;
}

export async function fillResourceDraft(
  page: Page,
  kind: ManagedResourceKindName,
  name = draftResourceName(kind),
): Promise<string> {
  await page.getByLabel("Namespace").fill("default");
  await resourceNameField(page).fill(name);

  switch (kind) {
    case "Agent":
      await page
        .getByLabel("Image")
        .selectOption("ghcr.io/hiveplane/echo-agent:latest");
      await page
        .getByRole("combobox", { name: "Runtime", exact: true })
        .selectOption("python");
      await page
        .getByRole("combobox", { name: "Model provider", exact: true })
        .selectOption("openai");
      await page.getByLabel("Model name").fill("gpt-5");
      break;
    case "AgentTask":
      await page.getByLabel("Agent ref").selectOption("assistant-agent");
      await page.getByLabel("Prompt").fill("Summarize the latest run.");
      await page.getByLabel("Retries").fill("1");
      break;
  }

  return name;
}

export async function mutateExistingResourceDraft(
  page: Page,
  kind: ManagedResourceKindName,
): Promise<void> {
  switch (kind) {
    case "Agent":
      await page.getByLabel("Model name").fill("gpt-4.1");
      break;
    case "AgentTask":
      await page.getByLabel("Prompt").fill("Summarize the updated task run.");
      break;
  }
}

export async function submitResourceForm(page: Page): Promise<void> {
  await page.locator(".resource-editor-actions .primary-button").click();
}

export async function previewResourceForm(page: Page): Promise<void> {
  await page.locator(".resource-editor-actions .secondary-button").click();
}

export function markResourceAsFailed(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
): void {
  state.resources.set(kind, [
    resourceFixture(kind, "default", resourceName(kind), defaultSpec(kind), {
      sync_state: "failed",
      last_sync_error: "Operator denied update.",
      last_synced_at: "2026-04-03T00:02:00Z",
    }),
  ]);
}

export function markResourceAsDeleted(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
): void {
  state.resources.set(kind, [
    resourceFixture(kind, "default", resourceName(kind), defaultSpec(kind), {
      deleted_at: "2026-04-03T00:09:00Z",
    }),
  ]);
}

export function emptyResourceKind(
  state: WorkspaceApiState,
  kind: ManagedResourceKindName,
): void {
  state.resources.set(kind, []);
}

export function defaultSpec(
  kind: ManagedResourceKindName,
): Record<string, unknown> {
  switch (kind) {
    case "Agent":
      return {
        template: {
          image: "ghcr.io/hiveplane/echo-agent:latest",
          runtime: "python",
          model: {
            provider: "openai",
            name: "gpt-5",
          },
        },
      };
    case "AgentTask":
      return {
        agentRef: "assistant-agent",
        input: {
          prompt: "Summarize the latest task run.",
        },
        timeout: "5m",
      };
  }
}

function resourceName(kind: ManagedResourceKindName): string {
  switch (kind) {
    case "Agent":
      return "assistant-agent";
    case "AgentTask":
      return "task-a";
  }
}

export async function expectShellNavigation(page: Page): Promise<void> {
  const navigation = page.getByRole("navigation", {
    name: "Workspace navigation",
  });
  await expect(navigation).toBeVisible();
  await expect(
    navigation.getByRole("button", { name: /Resources/i }),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: /^Sign out$/i })).toBeVisible();
}

export function validationError(field: string, message: string) {
  const entry = {
    field,
    message,
  };

  return {
    details: [entry],
    validation_errors: [entry],
  };
}

export function hostedErrorOverride(
  method: string,
  pathname: string,
  status: number,
  message: string,
  details: Record<string, unknown> = {},
) {
  return async (context: {
    method: string;
    pathname: string;
    route: Parameters<typeof apiErrorResponse>[0];
  }): Promise<boolean> => {
    if (context.method !== method || context.pathname !== pathname) {
      return false;
    }

    await apiErrorResponse(context.route, status, message, details);
    return true;
  };
}
