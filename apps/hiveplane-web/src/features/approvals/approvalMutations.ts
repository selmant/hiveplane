import { useMutation, useQueryClient } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import { pendingApprovalQueryKey } from "./approvalQueries";

interface DecisionInput {
  reason?: string;
}

function decisionPath(
  namespace: string,
  name: string,
  action: "approve" | "reject",
): string {
  return `/agent-tasks/${encodeURIComponent(namespace)}/${encodeURIComponent(name)}/${action}`;
}

async function submitDecision(
  namespace: string,
  name: string,
  action: "approve" | "reject",
  input: DecisionInput,
) {
  return apiRequest<{ decisionId: string }>(
    decisionPath(namespace, name, action),
    {
      method: "POST",
      body: input.reason?.trim() ? { reason: input.reason.trim() } : {},
    },
  );
}

export function useApprovalDecisionMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: ({
      namespace,
      name,
      action,
      reason,
    }: {
      namespace: string;
      name: string;
      action: "approve" | "reject";
      reason?: string;
    }) => submitDecision(namespace, name, action, { reason }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: pendingApprovalQueryKey(companyId),
      });
    },
  });
}
