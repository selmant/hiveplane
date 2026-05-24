import { useQueries, useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";

export type ManagedResourceKindName = "Agent" | "AgentTask";

export interface DesiredResourceResponse {
  kind: ManagedResourceKindName;
  namespace: string;
  name: string;
  spec: Record<string, unknown>;
  desired_revision: number;
  sync_state: "pending" | "applied" | "failed";
  last_synced_at: string | null;
  last_sync_error: string | null;
  deleted_at: string | null;
}

export interface DesiredResourceCollectionResponse {
  items: DesiredResourceResponse[];
}

export interface ResourceKindDescriptor {
  kind: ManagedResourceKindName;
  label: string;
  description: string;
  path: string;
}

export const resourceKinds: readonly ResourceKindDescriptor[] = [
  {
    kind: "Agent",
    label: "Agents",
    description: "Model-facing agents and their configuration",
    path: "/agents",
  },
  {
    kind: "AgentTask",
    label: "Tasks",
    description: "Scheduled or triggered task definitions",
    path: "/agent-tasks",
  },
] as const;

const resourceKindLookup = new Map(
  resourceKinds.map((kind) => [kind.kind, kind] as const),
);

export function isManagedResourceKindName(
  value: string | null,
): value is ManagedResourceKindName {
  return (
    value !== null && resourceKindLookup.has(value as ManagedResourceKindName)
  );
}

export function resourceKindDescriptor(
  kind: ManagedResourceKindName,
): ResourceKindDescriptor {
  const descriptor = resourceKindLookup.get(kind);
  if (!descriptor) {
    throw new Error(`Unsupported resource kind: ${kind}`);
  }

  return descriptor;
}

export function resourceCollectionPath(kind: ManagedResourceKindName): string {
  return resourceKindDescriptor(kind).path;
}

export function resourceCollectionQueryKey(
  companyId: string,
  kind: ManagedResourceKindName,
): readonly ["resources", string, ManagedResourceKindName] {
  return ["resources", companyId, kind];
}

export function resourceDetailQueryKey(
  companyId: string,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): readonly ["resource", string, ManagedResourceKindName, string, string] {
  return ["resource", companyId, kind, namespace, name];
}

export function resourceIdentityKey(
  resource: Pick<DesiredResourceResponse, "namespace" | "name">,
): string {
  return `${resource.namespace}/${resource.name}`;
}

export function resourceCollectionQueryOptions(
  companyId: string,
  kind: ManagedResourceKindName,
) {
  return {
    queryKey: resourceCollectionQueryKey(companyId, kind),
    queryFn: () =>
      apiRequest<DesiredResourceCollectionResponse>(
        resourceCollectionPath(kind),
      ),
  } as const;
}

export function resourceDetailQueryOptions(
  companyId: string,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
) {
  return {
    queryKey: resourceDetailQueryKey(companyId, kind, namespace, name),
    queryFn: () =>
      apiRequest<DesiredResourceResponse>(
        `${resourceCollectionPath(kind)}/${namespace}/${name}`,
      ),
  } as const;
}

export function useResourceCollections(companyId: string) {
  return useQueries({
    queries: resourceKinds.map((kind) =>
      resourceCollectionQueryOptions(companyId, kind.kind),
    ),
  });
}

export function useResourceDetail(
  companyId: string,
  kind: ManagedResourceKindName,
  namespace: string | null,
  name: string | null,
) {
  return useQuery({
    ...resourceDetailQueryOptions(companyId, kind, namespace ?? "", name ?? ""),
    enabled: namespace !== null && name !== null,
  });
}
