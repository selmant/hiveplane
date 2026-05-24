import { useMutation } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";

export type AgentDecisionAction = "pause" | "resume";

function agentDecisionPath(
  namespace: string,
  name: string,
  action: AgentDecisionAction,
): string {
  return `/agents/${encodeURIComponent(namespace)}/${encodeURIComponent(name)}/${action}`;
}

export function useAgentDecisionMutation() {
  return useMutation({
    mutationFn: ({
      namespace,
      name,
      action,
      reason,
    }: {
      namespace: string;
      name: string;
      action: AgentDecisionAction;
      reason?: string;
    }) =>
      apiRequest<{ decisionId: string }>(
        agentDecisionPath(namespace, name, action),
        {
          method: "POST",
          body: reason?.trim() ? { reason: reason.trim() } : {},
        },
      ),
  });
}
