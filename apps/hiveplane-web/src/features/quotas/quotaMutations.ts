import { useMutation, useQueryClient } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import {
  resourceCollectionQueryKey,
  resourceDetailQueryKey,
} from "../resources/resourceQueries";
import {
  companyQuotaPath,
  companyQuotaQueryKey,
  quotaPath,
  quotaQueryKey,
  type AgentQuotaView,
  type BudgetConfig,
  type CompanyQuotaView,
} from "./quotaQueries";

export interface UpdateQuotaInput {
  budget: BudgetConfig | null;
}

export async function updateQuota(
  namespace: string,
  agentName: string,
  input: UpdateQuotaInput,
): Promise<AgentQuotaView> {
  return apiRequest<AgentQuotaView>(quotaPath(namespace, agentName), {
    method: "PUT",
    body: input,
  });
}

export async function updateCompanyQuota(
  input: UpdateQuotaInput,
): Promise<CompanyQuotaView> {
  return apiRequest<CompanyQuotaView>(companyQuotaPath(), {
    method: "PUT",
    body: input,
  });
}

export function useUpdateQuotaMutation(
  companyId: string,
  namespace: string,
  agentName: string,
) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: (input: UpdateQuotaInput) =>
      updateQuota(namespace, agentName, input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: quotaQueryKey(companyId, namespace, agentName),
        }),
        queryClient.invalidateQueries({
          queryKey: resourceCollectionQueryKey(companyId, "Agent"),
        }),
        queryClient.invalidateQueries({
          queryKey: resourceDetailQueryKey(
            companyId,
            "Agent",
            namespace,
            agentName,
          ),
        }),
      ]);
    },
  });
}

export function useUpdateCompanyQuotaMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: (input: UpdateQuotaInput) => updateCompanyQuota(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: companyQuotaQueryKey(companyId),
        }),
        queryClient.invalidateQueries({
          queryKey: ["quota", companyId],
        }),
      ]);
    },
  });
}
