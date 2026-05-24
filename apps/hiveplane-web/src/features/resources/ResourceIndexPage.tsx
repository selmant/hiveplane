import { useMemo, useState } from "react";

import { AsyncState } from "../common/AsyncState";
import styles from "./ResourceIndexPage.module.css";
import { ResourceTable } from "./ResourceTable";
import { AgentTasksPanel } from "./AgentTasksPanel";
import { useAgentDecisionMutation } from "./agentDecisionMutations";
import { useDeleteResourceMutation } from "./ResourceMutationHooks";
import {
  type DesiredResourceResponse,
  resourceIdentityKey,
  resourceKinds,
  type ManagedResourceKindName,
  useResourceCollections,
} from "./resourceQueries";

export interface ResourceIndexPageProps {
  companyId: string;
  onCreateResource: (kind: ManagedResourceKindName) => void;
  onEditResource: (
    kind: ManagedResourceKindName,
    namespace: string,
    name: string,
  ) => void;
  onPreviewResource: (
    kind: ManagedResourceKindName,
    namespace: string,
    name: string,
  ) => void;
}

export function ResourceIndexPage({
  companyId,
  onCreateResource,
  onEditResource,
  onPreviewResource,
}: ResourceIndexPageProps) {
  const kindQueries = useResourceCollections(companyId);
  const [selectedKind, setSelectedKind] =
    useState<ManagedResourceKindName>("Agent");
  const [preferredSelectedResourceKey, setPreferredSelectedResourceKey] =
    useState<string | null>(null);
  const [actionFeedback, setActionFeedback] = useState<string | null>(null);

  const selectedKindIndex = resourceKinds.findIndex(
    (k) => k.kind === selectedKind,
  );
  const selectedQuery = kindQueries[selectedKindIndex];
  const deleteMutation = useDeleteResourceMutation(companyId, selectedKind);
  const agentDecisionMutation = useAgentDecisionMutation();

  const selectedItems = useMemo(
    () => selectedQuery?.data?.items ?? [],
    [selectedQuery?.data?.items],
  );

  const selectedResourceKey = useMemo(() => {
    if (selectedItems.length === 0) return null;
    return selectedItems.some(
      (r) => resourceIdentityKey(r) === preferredSelectedResourceKey,
    )
      ? preferredSelectedResourceKey
      : resourceIdentityKey(selectedItems[0]);
  }, [preferredSelectedResourceKey, selectedItems]);

  const selectedError =
    selectedQuery?.error instanceof Error ? selectedQuery.error.message : null;
  const actionBusy =
    deleteMutation.isPending || agentDecisionMutation.isPending;

  function switchKind(kind: ManagedResourceKindName) {
    setSelectedKind(kind);
    setPreferredSelectedResourceKey(null);
    setActionFeedback(null);
  }

  async function handleDeleteResource(resource: DesiredResourceResponse) {
    if (actionBusy) return;
    const identity = resourceIdentityKey(resource);
    if (!window.confirm(`Delete ${selectedKind} ${identity}?`)) return;
    setActionFeedback(null);
    try {
      await deleteMutation.mutateAsync({
        namespace: resource.namespace,
        name: resource.name,
      });
      setPreferredSelectedResourceKey(null);
      setActionFeedback(`Deleted ${selectedKind} ${identity}.`);
    } catch (error) {
      setActionFeedback(
        error instanceof Error ? error.message : "Unable to delete resource.",
      );
    }
  }

  async function handleAgentDecision(
    action: "pause" | "resume",
    resource: DesiredResourceResponse,
  ) {
    if (actionBusy) return;
    setActionFeedback(null);
    try {
      await agentDecisionMutation.mutateAsync({
        namespace: resource.namespace,
        name: resource.name,
        action,
      });
      setActionFeedback(
        `${action === "pause" ? "Paused" : "Resumed"} Agent ${resourceIdentityKey(resource)}.`,
      );
    } catch (error) {
      setActionFeedback(
        error instanceof Error ? error.message : "Unable to queue decision.",
      );
    }
  }

  const itemCount = selectedItems.length;
  const kindDescriptors = resourceKinds.map((k, i) => ({
    ...k,
    count: kindQueries[i]?.data?.items.length ?? 0,
    loading: kindQueries[i]?.isLoading ?? false,
  }));

  const selectedResource =
    selectedItems.find((r) => resourceIdentityKey(r) === selectedResourceKey) ??
    null;
  const showAgentTasks =
    selectedKind === "Agent" &&
    selectedResource !== null &&
    !selectedQuery?.isLoading;

  return (
    <section className={styles["resource-page"]}>
      {/* Kind tabs */}
      <div className={styles["kind-tabs"]}>
        {kindDescriptors.map((k) => (
          <button
            key={k.kind}
            type="button"
            className={
              selectedKind === k.kind
                ? `${styles["kind-tab"]} ${styles["kind-tab-active"]}`
                : styles["kind-tab"]
            }
            onClick={() => switchKind(k.kind)}
          >
            {k.label}
            <span className={styles["kind-tab-count"]}>
              {k.loading ? "…" : k.count}
            </span>
          </button>
        ))}
      </div>

      {/* Toolbar */}
      <div className={styles["resource-toolbar"]}>
        {!selectedQuery?.isLoading ? (
          <span className="state-pill state-pill-neutral">
            {itemCount} {selectedKind === "Agent" ? "agent" : "task"}
            {itemCount === 1 ? "" : "s"}
          </span>
        ) : null}
        {actionFeedback ? (
          <p className={styles["resource-feedback"]}>{actionFeedback}</p>
        ) : null}
        <span className={styles["toolbar-spacer"]} />
        {selectedKind === "Agent" ? (
          <button
            type="button"
            className="primary-button"
            onClick={() => onCreateResource("Agent")}
          >
            New Agent
          </button>
        ) : null}
      </div>

      <AsyncState
        title={selectedKind === "Agent" ? "Agents" : "Tasks"}
        description={`Loading the ${selectedKind === "Agent" ? "agent" : "task"} list.`}
        loading={selectedQuery?.isLoading ?? false}
        error={selectedError}
        empty={
          selectedItems.length === 0 && !(selectedQuery?.isLoading ?? false)
        }
        emptyTitle={
          selectedKind === "Agent" ? "No agents yet." : "No tasks yet."
        }
        emptyDescription={
          selectedKind === "Agent"
            ? "Create an Agent to declare your first desired-state workload."
            : "Tasks are generated by Agent runtime flows. None have been created yet."
        }
      >
        <ResourceTable
          companyId={companyId}
          kind={selectedKind}
          items={selectedItems}
          selectedResourceKey={selectedResourceKey}
          actionBusy={actionBusy}
          onSelectResource={(r) =>
            setPreferredSelectedResourceKey(resourceIdentityKey(r))
          }
          onEditResource={(r) =>
            onEditResource(selectedKind, r.namespace, r.name)
          }
          onPreviewResource={(r) =>
            onPreviewResource(selectedKind, r.namespace, r.name)
          }
          onDeleteResource={(r) => void handleDeleteResource(r)}
          onPauseAgent={(r) => void handleAgentDecision("pause", r)}
          onResumeAgent={(r) => void handleAgentDecision("resume", r)}
        />
      </AsyncState>

      {showAgentTasks ? (
        <AgentTasksPanel
          companyId={companyId}
          namespace={selectedResource.namespace}
          name={selectedResource.name}
        />
      ) : null}
    </section>
  );
}
