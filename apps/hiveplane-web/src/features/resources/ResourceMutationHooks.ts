import { useMutation, useQueryClient } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import {
  resourceCollectionPath,
  resourceCollectionQueryKey,
  resourceDetailQueryKey,
  type DesiredResourceResponse,
  type ManagedResourceKindName,
} from "./resourceQueries";

export interface ResourceWritePayload {
  namespace: string;
  name: string;
  spec: Record<string, unknown>;
}

function resourceDetailPath(
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): string {
  return `${resourceCollectionPath(kind)}/${encodeURIComponent(namespace)}/${encodeURIComponent(name)}`;
}

function invalidateResourceQueries(
  queryClient: ReturnType<typeof useQueryClient>,
  companyId: string,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): void {
  void queryClient.invalidateQueries({
    queryKey: resourceCollectionQueryKey(companyId, kind),
  });
  void queryClient.invalidateQueries({
    queryKey: resourceDetailQueryKey(companyId, kind, namespace, name),
  });
}

export function useCreateResourceMutation(
  companyId: string,
  kind: ManagedResourceKindName,
) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (payload: ResourceWritePayload) =>
      apiRequest<DesiredResourceResponse>(resourceCollectionPath(kind), {
        method: "POST",
        body: payload,
      }),
    onSuccess: (resource, payload) => {
      invalidateResourceQueries(
        queryClient,
        companyId,
        kind,
        payload.namespace,
        payload.name,
      );
      void queryClient.setQueryData(
        resourceDetailQueryKey(
          companyId,
          kind,
          resource.namespace,
          resource.name,
        ),
        resource,
      );
    },
  });
}

export function useUpdateResourceMutation(
  companyId: string,
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (payload: ResourceWritePayload) =>
      apiRequest<DesiredResourceResponse>(
        resourceDetailPath(kind, namespace, name),
        {
          method: "PUT",
          body: { spec: payload.spec },
        },
      ),
    onSuccess: (resource) => {
      invalidateResourceQueries(queryClient, companyId, kind, namespace, name);
      void queryClient.setQueryData(
        resourceDetailQueryKey(
          companyId,
          kind,
          resource.namespace,
          resource.name,
        ),
        resource,
      );
    },
  });
}

export function useDeleteResourceMutation(
  companyId: string,
  kind: ManagedResourceKindName,
) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async ({
      namespace,
      name,
    }: {
      namespace: string;
      name: string;
    }) =>
      apiRequest<DesiredResourceResponse>(
        resourceDetailPath(kind, namespace, name),
        {
          method: "DELETE",
        },
      ),
    onSuccess: (resource) => {
      invalidateResourceQueries(
        queryClient,
        companyId,
        kind,
        resource.namespace,
        resource.name,
      );
    },
  });
}
