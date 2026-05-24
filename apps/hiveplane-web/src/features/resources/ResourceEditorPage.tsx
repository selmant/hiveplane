import { useState } from "react";
import { useLocation } from "wouter";
import styles from "./ResourceEditorPage.module.css";

import { AsyncState } from "../common/AsyncState";
import { workspaceRoutes } from "../../lib/routes";
import type { ApiError } from "../../lib/api";
import type { ManagedResourceKindName } from "./resourceQueries";
import { resourceKindDescriptor, useResourceDetail } from "./resourceQueries";
import {
  useCreateResourceMutation,
  useUpdateResourceMutation,
} from "./ResourceMutationHooks";
import { ResourceEditorForm } from "./ResourceEditorForm";
import {
  buildManifestPreviewUrl,
  buildResourceEditorUrl,
  manifestPreviewStorageKey,
} from "./resourceRoutes";
import { AgentApprovalsPanel } from "./AgentApprovalsPanel";
import { AgentQuotaPanel } from "./AgentQuotaPanel";
import { AgentTasksPanel } from "./AgentTasksPanel";
import { AgentTaskHistoryPanel } from "./AgentTaskHistoryPanel";

export interface ResourceEditorPageProps {
  companyId: string;
  kind: ManagedResourceKindName;
  mode: "create" | "edit";
  namespace: string | null;
  name: string | null;
  onNavigate?: (next: string) => void;
}

function resourceIdentityLabel(
  namespace: string | null,
  name: string | null,
): string {
  if (!namespace || !name) return "Unspecified resource";
  return `${namespace}/${name}`;
}

function readAgentModelSummary(
  resource: { spec: Record<string, unknown> } | null,
): {
  profileRef: string;
  provider: string;
  modelName: string;
  secretRef: string;
} | null {
  if (!resource) return null;
  const spec = resource.spec;
  const template =
    spec.template && typeof spec.template === "object"
      ? (spec.template as Record<string, unknown>)
      : null;
  const model =
    template?.model && typeof template.model === "object"
      ? (template.model as Record<string, unknown>)
      : null;
  if (!model) return null;
  return {
    profileRef: typeof model.profileRef === "string" ? model.profileRef : "",
    provider: typeof model.provider === "string" ? model.provider : "",
    modelName: typeof model.name === "string" ? model.name : "",
    secretRef: typeof model.secretRef === "string" ? model.secretRef : "",
  };
}

export function ResourceEditorPage({
  companyId,
  kind,
  mode,
  namespace,
  name,
  onNavigate: onNavigateProp,
}: ResourceEditorPageProps) {
  const [, wouterNavigate] = useLocation();
  const onNavigate = onNavigateProp ?? wouterNavigate;
  const descriptor = resourceKindDescriptor(kind);
  const resourceQuery = useResourceDetail(companyId, kind, namespace, name);
  const createMutation = useCreateResourceMutation(companyId, kind);
  const updateMutation = useUpdateResourceMutation(
    companyId,
    kind,
    namespace ?? "",
    name ?? "",
  );
  const [successMessage, setSuccessMessage] = useState<string | null>(null);

  const initialResource = mode === "edit" ? (resourceQuery.data ?? null) : null;
  const loading = mode === "edit" ? resourceQuery.isLoading : false;
  const error =
    mode === "edit"
      ? resourceQuery.error instanceof Error
        ? resourceQuery.error.message
        : null
      : null;

  const editorFormKey =
    mode === "edit"
      ? `${kind}:${mode}:${initialResource?.namespace ?? namespace ?? ""}:${initialResource?.name ?? name ?? ""}:${initialResource?.desired_revision ?? "new"}`
      : `${kind}:${mode}`;

  async function handleSubmit(payload: {
    namespace: string;
    name: string;
    spec: Record<string, unknown>;
  }) {
    setSuccessMessage(null);

    if (mode === "create") {
      const created = await createMutation.mutateAsync(payload);
      setSuccessMessage(
        `Created ${created.kind} ${created.namespace}/${created.name}.`,
      );
      onNavigate(
        buildResourceEditorUrl({
          kind,
          mode: "edit",
          namespace: created.namespace,
          name: created.name,
        }),
      );
      return;
    }

    const updated = await updateMutation.mutateAsync(payload);
    setSuccessMessage(
      `Saved ${updated.kind} ${updated.namespace}/${updated.name}.`,
    );
  }

  function handlePreview(payload: {
    namespace: string;
    name: string;
    spec: Record<string, unknown>;
  }) {
    sessionStorage.setItem(
      manifestPreviewStorageKey({
        kind,
        namespace: payload.namespace,
        name: payload.name,
      }),
      JSON.stringify({ kind, mode, ...payload }),
    );
    onNavigate(
      buildManifestPreviewUrl({
        kind,
        namespace: payload.namespace,
        name: payload.name,
        source: "draft",
      }),
    );
  }

  const showSidebar = mode === "edit" && !!namespace && !!name;
  const agentModelSummary =
    kind === "Agent" ? readAgentModelSummary(initialResource) : null;

  return (
    <section className={styles["editor-page"]}>
      <div className={`workspace-card ${styles["editor-hero"]}`}>
        <div className={styles["hero-nav"]}>
          <button
            type="button"
            className="secondary-button"
            onClick={() => onNavigate(workspaceRoutes.resources)}
          >
            ← Agents
          </button>
          <span className="tag">{descriptor.label}</span>
        </div>
        <p className="state-eyebrow">
          {mode === "create" ? `New ${descriptor.label}` : descriptor.label}
        </p>
        <h2>
          {mode === "create"
            ? `New ${kind}`
            : resourceIdentityLabel(namespace, name)}
        </h2>
        <p className="card-copy">
          {mode === "create"
            ? `Author a new ${descriptor.label} through the hosted desired-resource API.`
            : `Update the stored ${descriptor.label} spec. Namespace and name are the URL identity and cannot be changed here.`}
        </p>
      </div>

      <AsyncState
        title={descriptor.label}
        description={
          mode === "edit"
            ? "Loading the selected resource."
            : "Preparing a blank resource form."
        }
        loading={loading}
        error={error}
        empty={mode === "edit" && (!namespace || !name)}
        emptyTitle="Missing resource identity."
        emptyDescription="The editor requires a namespace and name to load the selected resource."
      >
        <div className={showSidebar ? styles["editor-layout"] : undefined}>
          <ResourceEditorForm
            key={editorFormKey}
            companyId={companyId}
            kind={kind}
            mode={mode}
            initialResource={initialResource}
            loading={createMutation.isPending || updateMutation.isPending}
            mutationError={
              (createMutation.error ?? updateMutation.error) as
                | ApiError
                | Error
                | null
            }
            successMessage={successMessage}
            submitLabel={
              mode === "create"
                ? `Create ${descriptor.label}`
                : `Save ${descriptor.label}`
            }
            onPreview={handlePreview}
            onSubmit={handleSubmit}
          />

          {showSidebar ? (
            <aside className={styles["editor-aside"]}>
              {kind === "Agent" ? (
                <>
                  <section
                    className={`workspace-card ${styles["context-card"]}`}
                  >
                    <p className="state-eyebrow">LLM wiring</p>
                    <h3>Catalog-backed model config</h3>
                    <div className={styles["context-grid"]}>
                      <div>
                        <span>Profile</span>
                        <strong>
                          {agentModelSummary?.profileRef || "Direct entry"}
                        </strong>
                      </div>
                      <div>
                        <span>Provider</span>
                        <strong>
                          {agentModelSummary?.provider || "Unset"}
                        </strong>
                      </div>
                      <div>
                        <span>Model</span>
                        <strong>
                          {agentModelSummary?.modelName || "Unset"}
                        </strong>
                      </div>
                      <div>
                        <span>Secret ref</span>
                        <strong>
                          {agentModelSummary?.secretRef || "Cluster default"}
                        </strong>
                      </div>
                    </div>
                    <div className={styles["context-actions"]}>
                      <button
                        type="button"
                        className="secondary-button"
                        onClick={() => onNavigate(workspaceRoutes.llm)}
                      >
                        Open LLM catalog
                      </button>
                      <button
                        type="button"
                        className="secondary-button"
                        onClick={() => onNavigate(workspaceRoutes.quotas)}
                      >
                        Open quotas
                      </button>
                    </div>
                  </section>
                  <AgentQuotaPanel
                    companyId={companyId}
                    namespace={namespace}
                    name={name}
                  />
                  <AgentApprovalsPanel
                    companyId={companyId}
                    namespace={namespace}
                    name={name}
                  />
                  <AgentTasksPanel
                    companyId={companyId}
                    namespace={namespace}
                    name={name}
                  />
                </>
              ) : kind === "AgentTask" ? (
                <AgentTaskHistoryPanel
                  companyId={companyId}
                  namespace={namespace}
                  taskName={name}
                />
              ) : null}
            </aside>
          ) : null}
        </div>
      </AsyncState>
    </section>
  );
}
