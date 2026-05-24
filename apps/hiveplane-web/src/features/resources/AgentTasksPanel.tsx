import { Link } from "wouter";

import { buildResourceEditorUrl } from "./resourceRoutes";
import {
  resourceIdentityKey,
  resourceKinds,
  useResourceCollections,
} from "./resourceQueries";
import styles from "./SupportPanels.module.css";

interface AgentTasksPanelProps {
  companyId: string;
  namespace: string;
  name: string;
}

function readAgentRef(spec: Record<string, unknown>): string {
  return typeof spec.agentRef === "string" ? spec.agentRef : "";
}

function readPrompt(spec: Record<string, unknown>): string {
  const input =
    spec.input && typeof spec.input === "object"
      ? (spec.input as Record<string, unknown>)
      : {};
  return typeof input.prompt === "string" ? input.prompt : "No prompt stored.";
}

export function AgentTasksPanel({
  companyId,
  namespace,
  name,
}: AgentTasksPanelProps) {
  const resourceQueries = useResourceCollections(companyId);
  const taskKindIndex = resourceKinds.findIndex((k) => k.kind === "AgentTask");
  const taskQuery = resourceQueries[taskKindIndex];
  const tasks = (taskQuery?.data?.items ?? []).filter(
    (task) => task.namespace === namespace && readAgentRef(task.spec) === name,
  );

  return (
    <section className={styles["inline-panel"]}>
      <div className={styles["inline-panel-heading"]}>
        <div>
          <p className="state-eyebrow">Tasks</p>
          <h3>Assigned task records</h3>
        </div>
        <span className="state-pill state-pill-neutral">
          {tasks.length} task{tasks.length === 1 ? "" : "s"}
        </span>
      </div>

      {taskQuery?.isLoading ? (
        <p className="card-copy">Loading tasks…</p>
      ) : taskQuery?.error instanceof Error ? (
        <p className="form-error">{taskQuery.error.message}</p>
      ) : tasks.length === 0 ? (
        <p className="card-copy">
          No tasks yet. Schedule a Task to give this Agent something to do.
        </p>
      ) : (
        <div className={styles["agent-task-list"]}>
          {tasks.map((task) => (
            <Link
              key={resourceIdentityKey(task)}
              href={buildResourceEditorUrl({
                kind: "AgentTask",
                mode: "edit",
                namespace: task.namespace,
                name: task.name,
              })}
            >
              <span>
                <strong>{task.name}</strong>
                <small>{readPrompt(task.spec)}</small>
              </span>
              <em>v{task.desired_revision}</em>
            </Link>
          ))}
        </div>
      )}
    </section>
  );
}
