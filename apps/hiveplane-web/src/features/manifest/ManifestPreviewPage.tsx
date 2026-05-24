import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { useLocation, useSearch } from "wouter";
import styles from "./ManifestPreviewPage.module.css";

import { AsyncState } from "../common/AsyncState";
import { apiRequest } from "../../lib/api";
import { downloadYamlFile } from "../../lib/download";
import { workspaceRoutes } from "../../lib/routes";
import type { ManagedResourceKindName } from "../resources/resourceQueries";
import { useResourceDetail } from "../resources/resourceQueries";
import { ManifestPreview } from "./ManifestPreview";
import {
  manifestPreviewStorageKey,
  readManifestRouteState,
} from "../resources/resourceRoutes";

interface RenderManifestResponse {
  kind: string;
  name: string;
  namespace: string;
  yaml: string;
}

interface ManifestRequestPayload {
  kind: string;
  mode?: "create" | "edit";
  name: string;
  namespace: string;
  spec: Record<string, unknown>;
}

interface ManifestPreviewPageProps {
  companyId: string;
}

function readDraftPayload(
  kind: ManagedResourceKindName,
  namespace: string,
  name: string,
): ManifestRequestPayload | null {
  const stored = sessionStorage.getItem(
    manifestPreviewStorageKey({ kind, namespace, name }),
  );

  if (!stored) {
    return null;
  }

  try {
    const parsed = JSON.parse(stored) as ManifestRequestPayload;
    if (
      parsed &&
      typeof parsed === "object" &&
      typeof parsed.kind === "string" &&
      typeof parsed.namespace === "string" &&
      typeof parsed.name === "string" &&
      parsed.spec &&
      typeof parsed.spec === "object"
    ) {
      return parsed;
    }
  } catch {
    return null;
  }

  return null;
}

export function ManifestPreviewPage({ companyId }: ManifestPreviewPageProps) {
  const [, navigate] = useLocation();
  const search = useSearch();
  const route = readManifestRouteState(search);
  const routeIdentityReady = Boolean(
    route.kind && route.namespace && route.name,
  );
  const draftPayload = useMemo(() => {
    if (
      route.source !== "draft" ||
      !route.kind ||
      !route.namespace ||
      !route.name
    ) {
      return null;
    }

    return readDraftPayload(route.kind, route.namespace, route.name);
  }, [route.kind, route.name, route.namespace, route.source]);

  const resourceQuery = useResourceDetail(
    companyId,
    route.kind ?? "Agent",
    draftPayload || !routeIdentityReady ? null : route.namespace,
    draftPayload || !routeIdentityReady ? null : route.name,
  );

  const requestBody: ManifestRequestPayload | null =
    draftPayload ??
    (routeIdentityReady && resourceQuery.data
      ? {
          kind: resourceQuery.data.kind,
          namespace: resourceQuery.data.namespace,
          name: resourceQuery.data.name,
          spec: resourceQuery.data.spec,
        }
      : null);

  const manifestQuery = useQuery({
    queryKey: [
      "manifest-preview",
      companyId,
      route.kind,
      route.namespace,
      route.name,
      draftPayload ? "draft" : "resource",
    ],
    queryFn: () =>
      apiRequest<RenderManifestResponse>("/manifests/render", {
        method: "POST",
        body: requestBody,
      }),
    enabled: requestBody !== null,
  });

  const kind = route.kind ?? requestBody?.kind ?? "Agent";
  const namespace = route.namespace ?? requestBody?.namespace ?? "";
  const name = route.name ?? requestBody?.name ?? "";
  const sourceLabel = route.source === "draft" ? "Draft" : "Saved resource";
  const editorMode = draftPayload?.mode ?? "edit";

  function buildEditorUrl() {
    if (!route.kind) {
      return workspaceRoutes.resources;
    }
    const params = new URLSearchParams({
      kind: route.kind,
      mode: editorMode,
    });
    if (namespace) {
      params.set("namespace", namespace);
    }
    if (name) {
      params.set("name", name);
    }
    return `${workspaceRoutes.resources}?${params.toString()}`;
  }

  function handleDownload() {
    if (!manifestQuery.data) {
      return;
    }

    downloadYamlFile(
      `${kind.toLowerCase()}-${namespace}-${name}.yaml`,
      manifestQuery.data.yaml,
    );
  }

  return (
    <section className={styles["manifest-page"]}>
      <div className={`workspace-card ${styles["manifest-hero"]}`}>
        <p className="state-eyebrow">Manifest preview</p>
        <h2>Render and download manifest output from the workspace.</h2>
        <p className="card-copy">
          The browser posts the selected resource payload to the hosted render
          route and never reimplements YAML templating locally.
        </p>
      </div>

      <div className={styles["manifest-toolbar"]}>
        <button
          type="button"
          className="secondary-button"
          onClick={() => navigate(buildEditorUrl())}
        >
          Back to editor
        </button>
        <span className="workspace-badge">{sourceLabel}</span>
      </div>

      <AsyncState
        title="Manifest preview"
        description="Loading the selected resource and rendering YAML."
        loading={resourceQuery.isLoading || manifestQuery.isLoading}
        error={
          (resourceQuery.error instanceof Error
            ? resourceQuery.error.message
            : null) ??
          (manifestQuery.error instanceof Error
            ? manifestQuery.error.message
            : null)
        }
        empty={!requestBody}
        emptyTitle="Select a resource to preview."
        emptyDescription="The manifest route needs a resource kind, namespace, and name."
      >
        {manifestQuery.data ? (
          <ManifestPreview
            kind={manifestQuery.data.kind}
            namespace={manifestQuery.data.namespace}
            name={manifestQuery.data.name}
            sourceLabel={sourceLabel}
            yaml={manifestQuery.data.yaml}
            busy={manifestQuery.isFetching}
            onDownload={handleDownload}
          >
            <button
              className="secondary-button"
              type="button"
              onClick={() => navigate(buildEditorUrl())}
            >
              Return to workspace
            </button>
          </ManifestPreview>
        ) : null}
      </AsyncState>
    </section>
  );
}
