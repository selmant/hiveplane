import type {
  WorkspaceApiMockContext,
  WorkspaceApiMockOverride,
} from "../../helpers";
import type { ScenarioParams } from "../../catalog/scenarios.mjs";
import { kindDescriptor } from "../mock-runtime";
import type { ManagedResourceKindName } from "../../../src/features/resources/resourceQueries";

const managedResourceKinds = ["Agent", "AgentTask"] as const;

export function exactRoute(
  method: string,
  pathname: string,
  handler: (context: WorkspaceApiMockContext) => Promise<void> | void,
): WorkspaceApiMockOverride {
  return async (context) => {
    if (context.method !== method || context.pathname !== pathname) {
      return false;
    }

    await handler(context);
    return true;
  };
}

export function startsWithRoute(
  method: string,
  prefix: string,
  handler: (context: WorkspaceApiMockContext) => Promise<void> | void,
): WorkspaceApiMockOverride {
  return async (context) => {
    if (context.method !== method || !context.pathname.startsWith(prefix)) {
      return false;
    }

    await handler(context);
    return true;
  };
}

export function noContent(context: WorkspaceApiMockContext): Promise<void> {
  return context.route.fulfill({ status: 204 });
}

export function readStringParam(params: ScenarioParams, key: string): string {
  const value = params[key];
  if (typeof value !== "string") {
    throw new Error(`Expected scenario param "${key}" to be a string.`);
  }

  return value;
}

export function readExactStringParam<T extends string>(
  params: ScenarioParams,
  key: string,
  allowed: readonly T[],
): T {
  const value = readStringParam(params, key);
  if (!allowed.includes(value as T)) {
    throw new Error(
      `Expected scenario param "${key}" to be one of ${allowed.join(", ")}.`,
    );
  }

  return value as T;
}

export function readBooleanParam(params: ScenarioParams, key: string): boolean {
  const value = params[key];
  if (typeof value !== "boolean") {
    throw new Error(`Expected scenario param "${key}" to be a boolean.`);
  }

  return value;
}

export function readNullableNumberParam(
  params: ScenarioParams,
  key: string,
): number | null {
  const value = params[key];
  if (value === null || typeof value === "number") {
    return value;
  }

  throw new Error(`Expected scenario param "${key}" to be a number or null.`);
}

export function readStringArrayParam(
  params: ScenarioParams,
  key: string,
): string[] {
  const value = params[key];
  if (
    Array.isArray(value) &&
    value.every((item): item is string => typeof item === "string")
  ) {
    return [...value];
  }

  throw new Error(`Expected scenario param "${key}" to be a string array.`);
}

export function readManagedResourceKindParam(
  params: ScenarioParams,
  key: string,
): ManagedResourceKindName {
  const value = readStringParam(params, key);
  if (
    managedResourceKinds.includes(
      value as (typeof managedResourceKinds)[number],
    )
  ) {
    return value as ManagedResourceKindName;
  }

  throw new Error(
    `Expected scenario param "${key}" to be a managed resource kind.`,
  );
}

export function descriptor(kind: ManagedResourceKindName) {
  return kindDescriptor(kind);
}

export function existingResourceName(kind: ManagedResourceKindName): string {
  switch (kind) {
    case "Agent":
      return "assistant-agent";
    case "AgentTask":
      return "task-a";
  }
}
