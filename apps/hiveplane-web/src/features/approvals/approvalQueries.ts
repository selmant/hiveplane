import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";

export interface PendingApprovalItem {
  clusterId: string;
  namespace: string;
  name: string;
  agentRef: string;
  promptInitiator?: string;
  approvers: string[];
  timeout: string | null;
  promptPreview: string;
  requestedAt: string;
  reportedAt: string;
}

interface PendingApprovalList {
  items: PendingApprovalItem[];
}

function normalizeApprovers(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value
    .map((item) => (typeof item === "string" ? item.trim() : ""))
    .filter((item) => item.length > 0);
}

function normalizePromptInitiator(value: unknown): string | undefined {
  return typeof value === "string" && value.trim().length > 0
    ? value.trim()
    : undefined;
}

function normalizePendingApprovalList(
  response: PendingApprovalList,
): PendingApprovalList {
  return {
    items: response.items.map((item) => ({
      ...item,
      approvers: normalizeApprovers(item.approvers),
      promptInitiator: normalizePromptInitiator(item.promptInitiator),
    })),
  };
}

export function pendingApprovalQueryKey(
  companyId: string,
): readonly ["pending-approvals", string] {
  return ["pending-approvals", companyId];
}

export function usePendingApprovals(companyId: string) {
  return useQuery({
    queryKey: pendingApprovalQueryKey(companyId),
    queryFn: () =>
      apiRequest<PendingApprovalList>("/agent-tasks/pending-approval").then(
        normalizePendingApprovalList,
      ),
    refetchInterval: 30_000,
  });
}
