import { Link } from "wouter";

import { buildResourceEditorUrl } from "./resourceRoutes";
import { usePendingApprovals } from "../approvals/approvalQueries";
import styles from "./SupportPanels.module.css";

interface AgentApprovalsPanelProps {
  companyId: string;
  namespace: string;
  name: string;
}

function formatTime(value: string): string {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

export function AgentApprovalsPanel({
  companyId,
  namespace,
  name,
}: AgentApprovalsPanelProps) {
  const approvalsQuery = usePendingApprovals(companyId);
  const items = (approvalsQuery.data?.items ?? []).filter(
    (item) => item.namespace === namespace && item.agentRef === name,
  );
  const pendingCount = items.length;

  return (
    <section className={styles["inline-panel"]}>
      <div className={styles["inline-panel-heading"]}>
        <div>
          <p className="state-eyebrow">Approvals</p>
          <h3>Pending review queue</h3>
        </div>
        <span
          className={
            pendingCount > 0
              ? "state-pill state-pill-warning"
              : "state-pill state-pill-neutral"
          }
        >
          {pendingCount > 0 ? `${pendingCount} pending` : "All clear"}
        </span>
      </div>

      {approvalsQuery.isLoading ? (
        <p className="card-copy">Loading pending approvals…</p>
      ) : approvalsQuery.error instanceof Error ? (
        <p className="form-error">{approvalsQuery.error.message}</p>
      ) : items.length === 0 ? (
        <p className="card-copy">
          No approvals waiting. New decisions show up here when this Agent calls
          out to a tool that needs human sign-off.
        </p>
      ) : (
        <div className={styles["approval-mini-list"]}>
          {items.map((item) => (
            <Link
              key={`${item.clusterId}/${item.namespace}/${item.name}`}
              href={buildResourceEditorUrl({
                kind: "AgentTask",
                mode: "edit",
                namespace: item.namespace,
                name: item.name,
              })}
            >
              <span>
                <strong>{item.name}</strong>
                <small>Requested {formatTime(item.requestedAt)}</small>
              </span>
              <em>{item.promptInitiator ?? "Agent requested"}</em>
            </Link>
          ))}
        </div>
      )}
    </section>
  );
}
