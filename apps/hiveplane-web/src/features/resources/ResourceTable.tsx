import styles from "./ResourceTable.module.css";
import { IconEdit, IconEye, IconPause, IconPlay, IconTrash } from "./icons";
import {
  resourceIdentityKey,
  resourceKindDescriptor,
  type DesiredResourceResponse,
  type ManagedResourceKindName,
} from "./resourceQueries";

export interface ResourceTableProps {
  companyId: string;
  kind: ManagedResourceKindName;
  items: DesiredResourceResponse[];
  selectedResourceKey: string | null;
  actionBusy?: boolean;
  onSelectResource: (resource: DesiredResourceResponse) => void;
  onEditResource: (resource: DesiredResourceResponse) => void;
  onPreviewResource: (resource: DesiredResourceResponse) => void;
  onDeleteResource: (resource: DesiredResourceResponse) => void;
  onPauseAgent?: (resource: DesiredResourceResponse) => void;
  onResumeAgent?: (resource: DesiredResourceResponse) => void;
}

function formatTime(value: string | null): string {
  if (!value) return "—";
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function statusLabel(resource: DesiredResourceResponse): string {
  if (resource.deleted_at) return "Deleted";
  switch (resource.sync_state) {
    case "applied":
      return "Applied";
    case "pending":
      return "Pending";
    case "failed":
      return "Failed";
    default:
      return resource.sync_state;
  }
}

function statusTone(resource: DesiredResourceResponse): string {
  if (resource.deleted_at) return "state-pill state-pill-warning";
  switch (resource.sync_state) {
    case "applied":
      return "state-pill state-pill-positive";
    case "pending":
      return "state-pill state-pill-neutral";
    case "failed":
      return "state-pill state-pill-warning";
    default:
      return "state-pill";
  }
}

export function ResourceTable({
  kind,
  items,
  selectedResourceKey,
  actionBusy = false,
  onSelectResource,
  onEditResource,
  onPreviewResource,
  onDeleteResource,
  onPauseAgent,
  onResumeAgent,
}: ResourceTableProps) {
  const descriptor = resourceKindDescriptor(kind);

  return (
    <section className={`workspace-card ${styles["table-card"]}`}>
      <p className="state-eyebrow">{descriptor.label}</p>

      <div className={styles["table-scroll"]}>
        <table className={styles.table}>
          <thead>
            <tr>
              <th scope="col" className={styles["col-identity"]}>
                Identity
              </th>
              <th scope="col" className={styles["col-status"]}>
                Status
              </th>
              <th scope="col" className={styles["col-rev"]}>
                Rev
              </th>
              <th scope="col" className={styles["col-sync"]}>
                Last synced
              </th>
              <th scope="col" className={styles["col-actions"]}>
                <span className="sr-only">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {items.map((resource) => {
              const key = resourceIdentityKey(resource);
              const active = key === selectedResourceKey;

              return (
                <tr
                  key={key}
                  className={active ? styles["row-active"] : styles.row}
                  onClick={() => onSelectResource(resource)}
                >
                  <td className={styles["cell-identity"]}>
                    <strong>{resource.name}</strong>
                    <small>{resource.namespace}</small>
                  </td>
                  <td>
                    <span className={statusTone(resource)}>
                      {statusLabel(resource)}
                    </span>
                  </td>
                  <td className={styles["cell-meta"]}>
                    <code>v{resource.desired_revision}</code>
                  </td>
                  <td className={styles["cell-meta"]}>
                    {formatTime(resource.last_synced_at)}
                  </td>
                  <td
                    className={styles["cell-actions"]}
                    onClick={(e) => e.stopPropagation()}
                  >
                    <div className={styles["action-group"]}>
                      <button
                        type="button"
                        className={styles["action-btn"]}
                        aria-label={`Edit ${resource.namespace}/${resource.name}`}
                        data-tooltip="Edit"
                        title="Edit"
                        onClick={() => onEditResource(resource)}
                      >
                        <IconEdit />
                      </button>
                      <button
                        type="button"
                        className={styles["action-btn"]}
                        aria-label={`Preview manifest for ${resource.namespace}/${resource.name}`}
                        data-tooltip="Preview"
                        title="Preview"
                        onClick={() => onPreviewResource(resource)}
                      >
                        <IconEye />
                      </button>
                      {kind === "Agent" && !resource.deleted_at ? (
                        <>
                          <button
                            type="button"
                            className={styles["action-btn"]}
                            aria-label={`Pause ${resource.namespace}/${resource.name}`}
                            data-tooltip="Pause"
                            title="Pause"
                            disabled={actionBusy}
                            onClick={() => onPauseAgent?.(resource)}
                          >
                            <IconPause />
                          </button>
                          <button
                            type="button"
                            className={styles["action-btn"]}
                            aria-label={`Resume ${resource.namespace}/${resource.name}`}
                            data-tooltip="Resume"
                            title="Resume"
                            disabled={actionBusy}
                            onClick={() => onResumeAgent?.(resource)}
                          >
                            <IconPlay />
                          </button>
                        </>
                      ) : null}
                      <button
                        type="button"
                        className={`${styles["action-btn"]} ${styles["action-btn-danger"]}`}
                        aria-label={`Delete ${resource.namespace}/${resource.name}`}
                        data-tooltip="Delete"
                        title="Delete"
                        disabled={actionBusy}
                        onClick={() => onDeleteResource(resource)}
                      >
                        <IconTrash />
                      </button>
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
