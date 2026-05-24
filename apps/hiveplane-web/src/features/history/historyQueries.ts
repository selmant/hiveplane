import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import { normalizeLimit } from "../../lib/normalizeLimit";

export interface TaskExecutionIdentity {
  namespace: string;
  agentName: string;
  taskName: string;
  historyRef: string;
  attempt: number;
}

export interface BudgetUsageSummary {
  tokensUsed: number | null;
  costUsedUsd: number | null;
  budgetAction: string | null;
}

export interface RecoverySummary {
  mode: string | null;
  detail: string | null;
}

export interface TaskExecutionSummary {
  task: TaskExecutionIdentity;
  approvalDecisionId: string | null;
  lastRunCostUsd: number | null;
  lastRunDurationSecs: number | null;
  runCount: number;
  recovery: RecoverySummary;
  budget: BudgetUsageSummary;
  summaryTimestamp: string;
  capturedAt: string;
}

export interface TaskExecutionSummaryCollection {
  items: TaskExecutionSummary[];
}

export function recentHistoryQueryKey(
  companyId: string,
  limit: number,
): readonly ["history", string, "recent", number] {
  return ["history", companyId, "recent", normalizeLimit(limit, 200)];
}

export function recentHistoryQueryOptions(companyId: string, limit: number) {
  const normalizedLimit = normalizeLimit(limit, 200);

  return {
    queryKey: recentHistoryQueryKey(companyId, normalizedLimit),
    queryFn: () =>
      apiRequest<TaskExecutionSummaryCollection>(
        `/tasks/history/recent?limit=${normalizedLimit}`,
      ),
  } as const;
}

export function taskHistoryQueryKey(
  companyId: string,
  namespace: string,
  taskName: string,
  limit: number,
): readonly ["history", string, "task", string, string, number] {
  return [
    "history",
    companyId,
    "task",
    namespace,
    taskName,
    normalizeLimit(limit, 200),
  ];
}

export function taskHistoryQueryOptions(
  companyId: string,
  namespace: string | null,
  taskName: string | null,
  limit: number,
) {
  const normalizedNamespace = namespace?.trim() ?? "";
  const normalizedTaskName = taskName?.trim() ?? "";
  const normalizedLimit = normalizeLimit(limit, 200);

  return {
    queryKey:
      normalizedNamespace.length > 0 && normalizedTaskName.length > 0
        ? taskHistoryQueryKey(
            companyId,
            normalizedNamespace,
            normalizedTaskName,
            normalizedLimit,
          )
        : (["history", companyId, "task", "", "", normalizedLimit] as const),
    queryFn: () =>
      apiRequest<TaskExecutionSummaryCollection>(
        `/tasks/${normalizedNamespace}/${normalizedTaskName}/history?limit=${normalizedLimit}`,
      ),
    enabled: normalizedNamespace.length > 0 && normalizedTaskName.length > 0,
  } as const;
}

export function useRecentHistory(companyId: string, limit: number) {
  return useQuery(recentHistoryQueryOptions(companyId, limit));
}

export function useTaskHistory(
  companyId: string,
  namespace: string | null,
  taskName: string | null,
  limit: number,
) {
  return useQuery(
    taskHistoryQueryOptions(companyId, namespace, taskName, limit),
  );
}
