import { useState } from "react";

import { formatTime } from "../../lib/formatTime";
import { AsyncState } from "../common/AsyncState";
import { buildResourceEditorUrl } from "../resources/resourceRoutes";
import { useApprovalDecisionMutation } from "./approvalMutations";
import {
  usePendingApprovals,
  type PendingApprovalItem,
} from "./approvalQueries";
import styles from "./ApprovalPage.module.css";

function approverLabel(approvers: string[]): string {
  if (approvers.length === 0) return "No approver restriction reported";
  return approvers.join(", ");
}

function timeoutLabel(timeout: string | null): string {
  return timeout && timeout.trim().length > 0 ? timeout : "No timeout";
}

function fullTimestamp(value: string): string {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "full",
    timeStyle: "long",
  }).format(new Date(value));
}

function relativeTime(value: string): string {
  const timestamp = new Date(value).getTime();

  if (!Number.isFinite(timestamp)) {
    return formatTime(value);
  }

  const diffSeconds = Math.round((timestamp - Date.now()) / 1000);
  const absSeconds = Math.abs(diffSeconds);
  const units: Array<[Intl.RelativeTimeFormatUnit, number]> = [
    ["year", 60 * 60 * 24 * 365],
    ["month", 60 * 60 * 24 * 30],
    ["week", 60 * 60 * 24 * 7],
    ["day", 60 * 60 * 24],
    ["hour", 60 * 60],
    ["minute", 60],
  ];

  for (const [unit, secondsInUnit] of units) {
    if (absSeconds >= secondsInUnit) {
      return new Intl.RelativeTimeFormat("en-US", { numeric: "auto" }).format(
        Math.round(diffSeconds / secondsInUnit),
        unit,
      );
    }
  }

  return new Intl.RelativeTimeFormat("en-US", { numeric: "auto" }).format(
    diffSeconds,
    "second",
  );
}

function SummaryCard({
  title,
  value,
  caption,
}: {
  title: string;
  value: string;
  caption: string;
}) {
  return (
    <article className="workspace-card summary-card">
      <p className="state-eyebrow">{title}</p>
      <h3>{value}</h3>
      <p className="card-copy">{caption}</p>
    </article>
  );
}

function Timestamp({ label, value }: { label: string; value: string }) {
  return (
    <span className={styles["approval-timestamp"]}>
      {label}{" "}
      <time dateTime={value} title={fullTimestamp(value)}>
        {relativeTime(value)}
      </time>
    </span>
  );
}

function PromptPreview({ value }: { value: string }) {
  const [expanded, setExpanded] = useState(false);

  return (
    <section className={styles["approval-prompt-panel"]}>
      <div className={styles["approval-prompt-heading"]}>
        <p className="state-eyebrow">Prompt preview</p>
        <button
          className="secondary-button"
          type="button"
          aria-expanded={expanded}
          onClick={() => setExpanded((current) => !current)}
        >
          {expanded ? "Collapse" : "Show full prompt"}
        </button>
      </div>
      <pre
        className={
          expanded
            ? `${styles["approval-prompt"]} ${styles["approval-prompt-expanded"]}`
            : styles["approval-prompt"]
        }
      >
        {value}
      </pre>
    </section>
  );
}

function ApprovalCard({
  companyId,
  item,
}: {
  companyId: string;
  item: PendingApprovalItem;
}) {
  const [reason, setReason] = useState("");
  const [feedback, setFeedback] = useState<string | null>(null);
  const [feedbackType, setFeedbackType] = useState<"success" | "error">(
    "success",
  );
  const mutation = useApprovalDecisionMutation(companyId);

  async function handleDecision(action: "approve" | "reject") {
    setFeedback(null);

    try {
      await mutation.mutateAsync({
        namespace: item.namespace,
        name: item.name,
        action,
        reason,
      });
      setFeedbackType("success");
      setFeedback(
        `${action === "approve" ? "Approved" : "Rejected"} ${item.namespace}/${item.name}.`,
      );
      setReason("");
    } catch (error) {
      setFeedbackType("error");
      setFeedback(
        error instanceof Error ? error.message : "Unable to record decision.",
      );
    }
  }

  const busy = mutation.isPending;
  const agentUrl = buildResourceEditorUrl({
    kind: "Agent",
    mode: "edit",
    namespace: item.namespace,
    name: item.agentRef,
  });

  return (
    <article className={`workspace-card ${styles["approval-card"]}`}>
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Awaiting approval</p>
          <h3>
            {item.namespace}/{item.name}
          </h3>
        </div>
        <a
          className={`state-pill state-pill-neutral ${styles["approval-agent-link"]}`}
          href={agentUrl}
          title={`Open Agent ${item.namespace}/${item.agentRef}`}
        >
          {item.agentRef}
        </a>
      </div>

      <div className={styles["approval-meta"]}>
        <p className={styles["approval-time-row"]}>
          <Timestamp label="Requested" value={item.requestedAt} />
          <Timestamp label="Reported" value={item.reportedAt} />
        </p>
        {item.promptInitiator ? (
          <p className="card-copy">
            Initiated by {item.promptInitiator} through requesting Agent{" "}
            <a className={styles["approval-inline-link"]} href={agentUrl}>
              {item.namespace}/{item.agentRef}
            </a>
          </p>
        ) : (
          <p className="card-copy">
            Requested by Agent{" "}
            <a className={styles["approval-inline-link"]} href={agentUrl}>
              {item.namespace}/{item.agentRef}
            </a>
          </p>
        )}
        <p className="card-copy">Approvers: {approverLabel(item.approvers)}</p>
        <p className="card-copy">Timeout: {timeoutLabel(item.timeout)}</p>
      </div>

      <PromptPreview value={item.promptPreview} />

      {/* Visual separator between context and decision area */}
      <div
        className={styles["approval-decision-separator"]}
        aria-hidden="true"
      />

      <form className={styles["approval-actions"]}>
        <label className="field">
          <span>Decision note</span>
          <textarea
            rows={3}
            value={reason}
            disabled={busy}
            onChange={(event) => setReason(event.target.value)}
            placeholder="Optional context for the cluster audit trail."
          />
        </label>
        <div className={styles["approval-button-row"]}>
          <button
            className="primary-button"
            type="button"
            disabled={busy}
            onClick={(event) => {
              event.preventDefault();
              void handleDecision("approve");
            }}
          >
            {busy ? "Approving…" : "Approve"}
          </button>
          <button
            className={`secondary-button ${styles["approval-reject-btn"]}`}
            data-tone="danger"
            type="button"
            disabled={busy}
            onClick={(event) => {
              event.preventDefault();
              void handleDecision("reject");
            }}
          >
            {busy ? "Rejecting…" : "Reject"}
          </button>
        </div>
        {feedback ? (
          <p
            className={feedbackType === "error" ? "form-error" : "form-success"}
            aria-live="polite"
          >
            {feedback}
          </p>
        ) : null}
      </form>
    </article>
  );
}

export interface ApprovalPageProps {
  companyId: string;
}

export function ApprovalPage({ companyId }: ApprovalPageProps) {
  const approvalsQuery = usePendingApprovals(companyId);
  const items = approvalsQuery.data?.items ?? [];
  const showSummary = approvalsQuery.isLoading || items.length > 0;

  return (
    <section className={styles["approval-page"]}>
      <div className={`workspace-card ${styles["approval-hero"]}`}>
        <p className="state-eyebrow">Human approval</p>
        <h2>
          Review tasks paused behind approval before they resume in-cluster.
        </h2>
        <p className="card-copy">
          The hosted control plane shows tasks reported from the operator in
          AwaitingApproval so owners can approve or reject without leaving the
          workspace.
        </p>
      </div>

      {showSummary ? (
        <div className={styles["approval-summary-grid"]}>
          <SummaryCard
            title="Pending tasks"
            value={String(items.length)}
            caption="Tasks currently waiting for an explicit owner decision."
          />
          <SummaryCard
            title="Unique agents"
            value={String(new Set(items.map((item) => item.agentRef)).size)}
            caption="Distinct agent references represented in the queue."
          />
          <SummaryCard
            title="Approval model"
            value="Owner gated"
            caption="Decisions are recorded through the hosted API and replayed by the operator."
          />
        </div>
      ) : null}

      <AsyncState
        title="Pending approvals"
        description="Loading tasks currently waiting for owner approval."
        loading={approvalsQuery.isLoading}
        error={
          approvalsQuery.error instanceof Error
            ? approvalsQuery.error.message
            : null
        }
        empty={!approvalsQuery.isLoading && items.length === 0}
        emptyTitle="No pending approvals."
        emptyDescription="Tasks that enter AwaitingApproval will appear here on the next runtime report tick."
      >
        <div className={styles["approval-list"]}>
          {items.map((item) => (
            <ApprovalCard
              key={`${item.clusterId}/${item.namespace}/${item.name}`}
              companyId={companyId}
              item={item}
            />
          ))}
        </div>
      </AsyncState>
    </section>
  );
}
