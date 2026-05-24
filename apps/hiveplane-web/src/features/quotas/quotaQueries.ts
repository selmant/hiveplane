import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";

export type BudgetAction = "pause" | "alert" | "throttle";

export interface BudgetConfig {
  maxTokensPerHour: number | null;
  maxCostPerDay: string | number | null;
  action: BudgetAction | null;
  allowedModels: string[] | null;
}

export interface AgentQuotaRuntimeState {
  currentTokens: number;
  currentCostUsd: number;
  budgetStatus: string | null;
  enforcementAction: string | null;
  enforcementReason: string | null;
  sourceKind: string;
  sourceRef: string | null;
  capturedAt: string;
}

export interface AgentQuotaView {
  agent: {
    namespace: string;
    agentName: string;
  };
  desiredRevision: number;
  budget: BudgetConfig | null;
  runtime: AgentQuotaRuntimeState | null;
}

export interface CompanyQuotaRuntimeState {
  currentTokens: number;
  currentCostUsd: number;
  budgetStatus: string | null;
  enforcementAction: string | null;
  enforcementReason: string | null;
  capturedAt: string | null;
  pausedAgents: number;
}

export interface CompanyQuotaView {
  companyId: string;
  budget: BudgetConfig | null;
  runtime: CompanyQuotaRuntimeState;
}

export function quotaQueryKey(
  companyId: string,
  namespace: string,
  agentName: string,
): readonly ["quota", string, string, string] {
  return ["quota", companyId, namespace, agentName];
}

export function quotaPath(namespace: string, agentName: string): string {
  return `/agents/${namespace}/${agentName}/quota`;
}

export function companyQuotaPath(): string {
  return "/companies/current/quota";
}

export function quotaQueryOptions(
  companyId: string,
  namespace: string | null,
  agentName: string | null,
) {
  const normalizedNamespace = namespace?.trim() ?? "";
  const normalizedAgentName = agentName?.trim() ?? "";

  return {
    queryKey:
      normalizedNamespace.length > 0 && normalizedAgentName.length > 0
        ? quotaQueryKey(companyId, normalizedNamespace, normalizedAgentName)
        : (["quota", companyId, "", ""] as const),
    queryFn: () =>
      apiRequest<AgentQuotaView>(
        quotaPath(normalizedNamespace, normalizedAgentName),
      ),
    enabled: normalizedNamespace.length > 0 && normalizedAgentName.length > 0,
  } as const;
}

export function useAgentQuota(
  companyId: string,
  namespace: string | null,
  agentName: string | null,
) {
  return useQuery(quotaQueryOptions(companyId, namespace, agentName));
}

export function companyQuotaQueryKey(
  companyId: string,
): readonly ["company-quota", string] {
  return ["company-quota", companyId];
}

export function useCompanyQuota(companyId: string) {
  return useQuery({
    queryKey: companyQuotaQueryKey(companyId),
    queryFn: () => apiRequest<CompanyQuotaView>(companyQuotaPath()),
  });
}
