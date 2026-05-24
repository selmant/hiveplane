import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import styles from "./DashboardPage.module.css";
import type { WorkspaceSession } from "../../lib/session";
import { AsyncState } from "../common/AsyncState";
import {
  ClusterStatusCard,
  type CurrentClusterResponse,
} from "../cluster/ClusterStatusCard";

interface CompanyResponse {
  id: string;
  display_name: string;
  slug: string;
}

interface TaskExecutionSummary {
  task: {
    namespace: string;
    agentName: string;
    taskName: string;
    historyRef: string;
    attempt: number;
  };
  lastRunCostUsd: number | null;
  lastRunDurationSecs: number | null;
  runCount: number;
  recovery: {
    mode: string | null;
    detail: string | null;
  };
  budget: {
    tokensUsed: number | null;
    costUsedUsd: number | null;
    budgetAction: string | null;
  };
  summaryTimestamp: string;
  capturedAt: string;
}

interface TaskExecutionSummaryCollection {
  items: TaskExecutionSummary[];
}

interface AuditEvent {
  actorType: string;
  actorId: string | null;
  eventType: string;
  outcome: string;
  target: {
    kind: string;
    namespace: string | null;
    name: string | null;
  };
  payload: Record<string, unknown>;
  occurredAt: string;
}

interface AuditEventCollection {
  items: AuditEvent[];
}

function companyQueryKey(companyId: string): readonly ["company", string] {
  return ["company", companyId];
}

function clusterQueryKey(companyId: string): readonly ["cluster", string] {
  return ["cluster", companyId];
}

function historyQueryKey(companyId: string): readonly ["history", string] {
  return ["history", companyId];
}

function auditQueryKey(companyId: string): readonly ["audit", string] {
  return ["audit", companyId];
}

function formatTime(value: string): string {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function formatDuration(seconds: number | null): string {
  if (seconds === null) {
    return "Not available";
  }

  if (seconds < 60) {
    return `${seconds}s`;
  }

  if (seconds % 3600 === 0) {
    return `${seconds / 3600}h`;
  }

  if (seconds % 60 === 0) {
    return `${seconds / 60}m`;
  }

  return `${Math.round(seconds / 60)}m`;
}

function formatCurrency(value: number | null): string {
  if (value === null) {
    return "Not available";
  }

  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
  }).format(value);
}

function summarizePayload(payload: Record<string, unknown>): string {
  const entries = Object.entries(payload).slice(0, 2);
  if (entries.length === 0) {
    return "No payload";
  }

  return entries
    .map(
      ([key, value]) =>
        `${key}: ${typeof value === "string" ? value : JSON.stringify(value)}`,
    )
    .join(" · ");
}

function historyFallbackTitle(audit: AuditEvent | undefined): string {
  return audit ? audit.eventType : "No operator activity";
}

export interface DashboardPageProps {
  session: WorkspaceSession;
}

export function DashboardPage({ session }: DashboardPageProps) {
  const companyQuery = useQuery({
    queryKey: companyQueryKey(session.company_id),
    queryFn: () => apiRequest<CompanyResponse>("/companies/current"),
  });

  const clusterQuery = useQuery({
    queryKey: clusterQueryKey(session.company_id),
    queryFn: () => apiRequest<CurrentClusterResponse>("/clusters/current"),
  });

  const historyQuery = useQuery({
    queryKey: historyQueryKey(session.company_id),
    queryFn: () =>
      apiRequest<TaskExecutionSummaryCollection>(
        "/tasks/history/recent?limit=3",
      ),
  });

  const auditQuery = useQuery({
    queryKey: auditQueryKey(session.company_id),
    queryFn: () => apiRequest<AuditEventCollection>("/audit/events?limit=3"),
  });

  const latestHistory = historyQuery.data?.items[0];
  const latestAudit = auditQuery.data?.items[0];
  const historyItems = historyQuery.data?.items ?? [];
  const hasHistory = historyItems.length > 0;
  const auditItems = auditQuery.data?.items ?? [];
  const canShowAuditFallback =
    !historyQuery.isLoading &&
    !historyQuery.error &&
    !hasHistory &&
    auditItems.length > 0;

  return (
    <section className={styles["dashboard-page"]}>
      <div className={styles["dashboard-hero"]}>
        <div className={styles["dashboard-hero-copy"]}>
          <p className="state-eyebrow">Signed-in control plane</p>
          <h2>Operate the company workspace from a single browser frame.</h2>
          <p className="card-copy">
            The hosted API owns company identity, cluster registration, resource
            browsing, history, and audit. This surface keeps the read path in
            one place and makes the active cluster state visible at a glance.
          </p>
        </div>

        <AsyncState
          title="Company"
          description="Loading the current company from the hosted API."
          loading={companyQuery.isLoading}
          error={
            companyQuery.error instanceof Error
              ? companyQuery.error.message
              : null
          }
          emptyTitle="No company session was returned."
          emptyDescription="The browser is authenticated, but the hosted API did not return a company."
          empty={
            !companyQuery.isLoading && !companyQuery.error && !companyQuery.data
          }
        >
          {companyQuery.data ? (
            <article className={styles["company-panel"]}>
              <div>
                <p className="state-eyebrow">Company</p>
                <h3>{companyQuery.data.display_name}</h3>
              </div>
              <dl>
                <div>
                  <dt>Company ID</dt>
                  <dd>
                    <code>{companyQuery.data.id}</code>
                  </dd>
                </div>
                <div>
                  <dt>Slug</dt>
                  <dd>
                    <code>{companyQuery.data.slug}</code>
                  </dd>
                </div>
              </dl>
            </article>
          ) : null}
        </AsyncState>
      </div>

      <div className={styles["dashboard-grid"]}>
        <AsyncState
          title="Cluster status"
          description="Loading the current cluster registration and heartbeat."
          loading={clusterQuery.isLoading}
          error={
            clusterQuery.error instanceof Error
              ? clusterQuery.error.message
              : null
          }
          emptyTitle="No cluster is registered yet."
          emptyDescription="Register the cluster from the bootstrap bundle before the status card can populate."
          empty={
            !clusterQuery.isLoading && !clusterQuery.error && !clusterQuery.data
          }
        >
          {clusterQuery.data ? (
            <ClusterStatusCard
              cluster={clusterQuery.data}
              sessionCompanyId={session.company_id}
            />
          ) : null}
        </AsyncState>

        <AsyncState
          title="Recent execution history"
          description="Loading the latest task execution summaries."
          loading={historyQuery.isLoading}
          error={
            historyQuery.error instanceof Error
              ? historyQuery.error.message
              : null
          }
          emptyTitle="No task execution history yet."
          emptyDescription="History appears once the operator executes a task and reports a summary. Seeded resources only create desired state."
          empty={
            !historyQuery.isLoading &&
            !historyQuery.error &&
            !hasHistory &&
            !canShowAuditFallback
          }
        >
          <article className={`workspace-card ${styles["activity-card"]}`}>
            <div className="card-heading">
              <div>
                <p className="state-eyebrow">
                  {hasHistory ? "Recent history" : "Recent activity"}
                </p>
                <h3>
                  {latestHistory
                    ? latestHistory.task.taskName
                    : historyFallbackTitle(latestAudit)}
                </h3>
              </div>
              {latestHistory ? (
                <span className="state-pill state-pill-neutral">
                  {latestHistory.runCount} runs
                </span>
              ) : canShowAuditFallback && latestAudit ? (
                <span className="state-pill state-pill-positive">
                  {latestAudit.outcome}
                </span>
              ) : null}
            </div>
            {latestHistory ? (
              <div className={styles["activity-list"]}>
                {historyItems.map((item) => (
                  <div key={item.task.historyRef}>
                    <p>
                      <strong>{item.task.taskName}</strong>
                    </p>
                    <p>
                      <strong>{item.task.namespace}</strong> /{" "}
                      <strong>{item.task.agentName}</strong>
                    </p>
                    <p>Last run cost {formatCurrency(item.lastRunCostUsd)}</p>
                    <p>
                      Last run duration{" "}
                      {formatDuration(item.lastRunDurationSecs)}
                    </p>
                    <p>Recovered via {item.recovery.mode ?? "manual review"}</p>
                    <p>Updated {formatTime(item.capturedAt)}</p>
                  </div>
                ))}
              </div>
            ) : canShowAuditFallback ? (
              <div className={styles["activity-list"]}>
                <p className={styles["activity-note"]}>
                  No executions have been recorded yet. Showing audit activity
                  instead, which is expected after seed data creates desired
                  resources before an operator runs tasks.
                </p>
                {auditItems.map((item) => (
                  <div key={`${item.eventType}/${item.occurredAt}`}>
                    <p>
                      <strong>{item.eventType}</strong>
                    </p>
                    <p>
                      Actor <strong>{item.actorType}</strong>
                      {item.actorId ? ` / ${item.actorId}` : ""}
                    </p>
                    <p>
                      Target <strong>{item.target.kind}</strong>
                      {item.target.namespace
                        ? ` / ${item.target.namespace}`
                        : ""}
                      {item.target.name ? ` / ${item.target.name}` : ""}
                    </p>
                    <p>{summarizePayload(item.payload)}</p>
                    <p>Occurred {formatTime(item.occurredAt)}</p>
                  </div>
                ))}
              </div>
            ) : null}
          </article>
        </AsyncState>

        <AsyncState
          title="Recent audit"
          description="Loading the latest audit event stream entries."
          loading={auditQuery.isLoading}
          error={
            auditQuery.error instanceof Error ? auditQuery.error.message : null
          }
          emptyTitle="No audit events yet."
          emptyDescription="Owner and cluster events will appear here after the first control-plane changes."
          empty={
            !auditQuery.isLoading &&
            !auditQuery.error &&
            !auditQuery.data?.items.length
          }
        >
          <article className={`workspace-card ${styles["activity-card"]}`}>
            <div className="card-heading">
              <div>
                <p className="state-eyebrow">Audit</p>
                <h3>{latestAudit ? latestAudit.eventType : "No events"}</h3>
              </div>
              {latestAudit ? (
                <span className="state-pill state-pill-positive">
                  {latestAudit.outcome}
                </span>
              ) : null}
            </div>
            {latestAudit ? (
              <div className={styles["activity-list"]}>
                <p>
                  Actor <strong>{latestAudit.actorType}</strong>
                </p>
                <p>
                  Target <strong>{latestAudit.target.kind}</strong>
                  {latestAudit.target.namespace
                    ? ` / ${latestAudit.target.namespace}`
                    : ""}
                  {latestAudit.target.name
                    ? ` / ${latestAudit.target.name}`
                    : ""}
                </p>
                <p>{summarizePayload(latestAudit.payload)}</p>
                <p>Occurred {formatTime(latestAudit.occurredAt)}</p>
              </div>
            ) : null}
          </article>
        </AsyncState>
      </div>
    </section>
  );
}
