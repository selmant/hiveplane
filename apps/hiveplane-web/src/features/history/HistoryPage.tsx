import { useState, type FormEvent } from "react";

import { formatTime } from "../../lib/formatTime";
import { AsyncState } from "../common/AsyncState";
import styles from "./HistoryPage.module.css";
import {
  recentHistoryQueryOptions,
  type TaskExecutionSummary,
  useRecentHistory,
  useTaskHistory,
} from "./historyQueries";

function formatDuration(seconds: number | null): string {
  if (seconds === null) {
    return "Not recorded";
  }

  if (seconds < 60) {
    return Number.isInteger(seconds) ? `${seconds}s` : `${seconds.toFixed(1)}s`;
  }

  const minutes = seconds / 60;
  if (Number.isInteger(minutes)) {
    if (minutes >= 60 && Number.isInteger(minutes / 60)) {
      return `${minutes / 60}h`;
    }

    return `${minutes}m`;
  }

  return `${minutes.toFixed(1)}m`;
}

function formatCurrency(value: number | null): string {
  if (value === null) {
    return "Not recorded";
  }

  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
  }).format(value);
}

function HistoryRow({ summary }: { summary: TaskExecutionSummary }) {
  return (
    <tr>
      <td>
        <strong>{summary.task.taskName}</strong>
        <span>
          {summary.task.namespace}/{summary.task.agentName}
        </span>
      </td>
      <td>{summary.task.historyRef}</td>
      <td>{summary.approvalDecisionId ?? "Not recorded"}</td>
      <td>Attempt {summary.task.attempt}</td>
      <td>{formatDuration(summary.lastRunDurationSecs)}</td>
      <td>{formatCurrency(summary.lastRunCostUsd)}</td>
      <td>{summary.recovery.mode ?? "manual"}</td>
      <td>
        {summary.budget.tokensUsed === null
          ? "Not recorded"
          : `${summary.budget.tokensUsed} tokens`}
      </td>
      <td>{formatCurrency(summary.budget.costUsedUsd)}</td>
      <td>{summary.budget.budgetAction ?? "Not recorded"}</td>
      <td>{summary.runCount}</td>
      <td>{formatTime(summary.capturedAt)}</td>
    </tr>
  );
}

export interface HistoryPageProps {
  companyId: string;
}

export function HistoryPage({ companyId }: HistoryPageProps) {
  const [recentLimitInput, setRecentLimitInput] = useState("5");
  const [lookupNamespace, setLookupNamespace] = useState("");
  const [lookupTaskName, setLookupTaskName] = useState("");
  const [lookupLimitInput, setLookupLimitInput] = useState("10");
  const [appliedLookup, setAppliedLookup] = useState<{
    namespace: string;
    taskName: string;
    limit: number;
  } | null>(null);

  const recentLimit = Number.parseInt(recentLimitInput, 10);
  const lookupLimit = Number.parseInt(lookupLimitInput, 10);

  const recentQuery = useRecentHistory(companyId, recentLimit);
  const taskQuery = useTaskHistory(
    companyId,
    appliedLookup?.namespace ?? null,
    appliedLookup?.taskName ?? null,
    appliedLookup?.limit ?? 10,
  );

  function handleLookupSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const namespace = lookupNamespace.trim();
    const taskName = lookupTaskName.trim();
    if (namespace.length === 0 || taskName.length === 0) {
      setAppliedLookup(null);
      return;
    }

    setAppliedLookup({
      namespace,
      taskName,
      limit: Number.isFinite(lookupLimit) && lookupLimit > 0 ? lookupLimit : 10,
    });
  }

  return (
    <section className={styles["history-page"]}>
      <div className={`workspace-card ${styles["history-hero"]}`}>
        <p className="state-eyebrow">History</p>
        <h2>Review recent executions and task-scoped run history.</h2>
        <p className="card-copy">
          The workspace reads hosted summaries only, so the owner can inspect
          recoveries, duration, cost, and run counts without leaving the
          browser.
        </p>
      </div>

      <aside className={styles["history-route-note"]}>
        <span className="state-pill state-pill-neutral">Secondary view</span>
        <p>
          History is now available from AgentTask resource editors. This page
          remains available by URL for broad recent-history lookup.
        </p>
      </aside>

      <div className={styles["history-control-grid"]}>
        <article className={`workspace-card ${styles["history-control-card"]}`}>
          <p className="state-eyebrow">Recent history limit</p>
          <div className="field">
            <span>Rows to show</span>
            <input
              inputMode="numeric"
              min="1"
              type="number"
              value={recentLimitInput}
              onChange={(event) => setRecentLimitInput(event.target.value)}
            />
          </div>
        </article>

        <form
          className={`workspace-card ${styles["history-control-card"]}`}
          onSubmit={handleLookupSubmit}
        >
          <p className="state-eyebrow">Task lookup</p>
          <div className={styles["history-form-grid"]}>
            <label className="field">
              <span>Namespace</span>
              <input
                value={lookupNamespace}
                onChange={(event) => setLookupNamespace(event.target.value)}
                placeholder="default"
              />
            </label>
            <label className="field">
              <span>Task name</span>
              <input
                value={lookupTaskName}
                onChange={(event) => setLookupTaskName(event.target.value)}
                placeholder="task-a"
              />
            </label>
            <label className="field">
              <span>Limit</span>
              <input
                inputMode="numeric"
                min="1"
                type="number"
                value={lookupLimitInput}
                onChange={(event) => setLookupLimitInput(event.target.value)}
              />
            </label>
          </div>
          <button className="primary-button" type="submit">
            Load task history
          </button>
        </form>
      </div>

      <AsyncState
        title="Recent execution summaries"
        description="Loading the most recent hosted task summaries."
        loading={recentQuery.isLoading}
        error={
          recentQuery.error instanceof Error ? recentQuery.error.message : null
        }
        empty={!recentQuery.data?.items.length}
        emptyTitle="No recent executions yet."
        emptyDescription="Once the cluster reports task summaries, the latest runs will appear here."
      >
        <article className={`workspace-card ${styles["history-table-card"]}`}>
          <div className="card-heading">
            <div>
              <p className="state-eyebrow">Recent runs</p>
              <h3>{recentQuery.data?.items.length ?? 0} summaries</h3>
            </div>
            <span className="state-pill state-pill-neutral">
              Limit{" "}
              {recentHistoryQueryOptions(companyId, recentLimit).queryKey[3]}
            </span>
          </div>

          <div className={styles["history-table-wrap"]}>
            <table className={styles["history-table"]}>
              <thead>
                <tr>
                  <th>Task</th>
                  <th>History ref</th>
                  <th>Approval decision</th>
                  <th>Attempt</th>
                  <th>Duration</th>
                  <th>Cost</th>
                  <th>Recovery</th>
                  <th>Budget tokens</th>
                  <th>Budget cost</th>
                  <th>Budget action</th>
                  <th>Runs</th>
                  <th>Captured</th>
                </tr>
              </thead>
              <tbody>
                {recentQuery.data?.items.map((summary) => (
                  <HistoryRow
                    key={`${summary.task.namespace}/${summary.task.taskName}/${summary.task.historyRef}/${summary.task.attempt}`}
                    summary={summary}
                  />
                ))}
              </tbody>
            </table>
          </div>
        </article>
      </AsyncState>

      <AsyncState
        title="Task-scoped history"
        description="Loading the selected task history from hosted summaries."
        loading={taskQuery.isLoading}
        error={
          taskQuery.error instanceof Error ? taskQuery.error.message : null
        }
        empty={
          !appliedLookup ||
          (!!appliedLookup &&
            !taskQuery.isLoading &&
            !taskQuery.error &&
            !taskQuery.data?.items.length)
        }
        emptyTitle={
          appliedLookup
            ? "No history found for that task."
            : "Choose a task to inspect."
        }
        emptyDescription={
          appliedLookup
            ? "The hosted summaries returned no runs for the selected namespace and task name."
            : "Enter a namespace and task name to load the task-scoped history view."
        }
      >
        {taskQuery.data ? (
          <div className={styles["history-card-grid"]}>
            {taskQuery.data.items.map((summary) => (
              <article
                key={`${summary.task.namespace}/${summary.task.taskName}/${summary.task.historyRef}/${summary.task.attempt}`}
                className={`workspace-card ${styles["history-entry-card"]}`}
              >
                <div className="card-heading">
                  <div>
                    <p className="state-eyebrow">Task execution</p>
                    <h3>{summary.task.taskName}</h3>
                  </div>
                  <span className="state-pill state-pill-neutral">
                    Attempt {summary.task.attempt}
                  </span>
                </div>

                <p className="card-copy">
                  {summary.task.namespace}/{summary.task.agentName} ·{" "}
                  {summary.task.historyRef}
                </p>
                <div className={styles["history-entry-meta"]}>
                  <div>
                    <span>Approval decision</span>
                    <strong>
                      {summary.approvalDecisionId ?? "Not recorded"}
                    </strong>
                  </div>
                  <div>
                    <span>Duration</span>
                    <strong>
                      {formatDuration(summary.lastRunDurationSecs)}
                    </strong>
                  </div>
                  <div>
                    <span>Cost</span>
                    <strong>{formatCurrency(summary.lastRunCostUsd)}</strong>
                  </div>
                  <div>
                    <span>Recovery</span>
                    <strong>{summary.recovery.mode ?? "manual"}</strong>
                  </div>
                  <div>
                    <span>Budget tokens</span>
                    <strong>
                      {summary.budget.tokensUsed === null
                        ? "Not recorded"
                        : `${summary.budget.tokensUsed} tokens`}
                    </strong>
                  </div>
                  <div>
                    <span>Budget cost</span>
                    <strong>
                      {formatCurrency(summary.budget.costUsedUsd)}
                    </strong>
                  </div>
                  <div>
                    <span>Budget action</span>
                    <strong>
                      {summary.budget.budgetAction ?? "Not recorded"}
                    </strong>
                  </div>
                  <div>
                    <span>Captured</span>
                    <strong>{formatTime(summary.capturedAt)}</strong>
                  </div>
                </div>
              </article>
            ))}
          </div>
        ) : null}
      </AsyncState>
    </section>
  );
}
