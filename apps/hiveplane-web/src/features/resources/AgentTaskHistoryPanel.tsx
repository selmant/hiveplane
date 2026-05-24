import { useTaskHistory } from "../history/historyQueries";
import styles from "./SupportPanels.module.css";

interface AgentTaskHistoryPanelProps {
  companyId: string;
  namespace: string;
  taskName: string;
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

function formatDuration(seconds: number | null): string {
  if (seconds === null) {
    return "Not available";
  }

  if (seconds < 60) {
    return `${seconds}s`;
  }

  return `${Math.round(seconds / 60)}m`;
}

function formatTime(value: string): string {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

export function AgentTaskHistoryPanel({
  companyId,
  namespace,
  taskName,
}: AgentTaskHistoryPanelProps) {
  const canLoad = namespace.trim().length > 0 && taskName.trim().length > 0;
  const historyQuery = useTaskHistory(
    companyId,
    canLoad ? namespace : null,
    canLoad ? taskName : null,
    10,
  );
  const items = historyQuery.data?.items ?? [];

  return (
    <section className={`${styles["resource-span"]} ${styles["inline-panel"]}`}>
      <div className={styles["inline-panel-heading"]}>
        <div>
          <p className="state-eyebrow">Task history</p>
          <h3>Execution timeline</h3>
        </div>
        <span className="state-pill state-pill-neutral">
          {items.length} recorded
        </span>
      </div>

      {!canLoad ? (
        <p className="card-copy">
          Save the task namespace and name before execution history can load.
        </p>
      ) : historyQuery.isLoading ? (
        <p className="card-copy">Loading execution history...</p>
      ) : historyQuery.error instanceof Error ? (
        <p className="form-error">{historyQuery.error.message}</p>
      ) : items.length === 0 ? (
        <p className="card-copy">
          No executions recorded yet. History appears here once the operator
          runs a task and reports the summary.
        </p>
      ) : (
        <div className={styles["history-timeline"]}>
          {items.map((item) => (
            <article key={item.task.historyRef}>
              <div>
                <strong>{item.task.taskName}</strong>
                <span>Attempt {item.task.attempt}</span>
              </div>
              <dl>
                <div>
                  <dt>Runs</dt>
                  <dd>{item.runCount}</dd>
                </div>
                <div>
                  <dt>Cost</dt>
                  <dd>{formatCurrency(item.lastRunCostUsd)}</dd>
                </div>
                <div>
                  <dt>Duration</dt>
                  <dd>{formatDuration(item.lastRunDurationSecs)}</dd>
                </div>
                <div>
                  <dt>Recovery</dt>
                  <dd>{item.recovery.mode ?? "None"}</dd>
                </div>
              </dl>
              <p>Captured {formatTime(item.capturedAt)}</p>
            </article>
          ))}
        </div>
      )}
    </section>
  );
}
