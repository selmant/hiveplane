import {
  isManagedResourceKindName,
  type ManagedResourceKindName,
} from "./resourceQueries";
import { workspaceRoutes } from "../../lib/routes";

export type ResourceEditorMode = "create" | "edit";

export interface ResourceEditorRouteState {
  kind: ManagedResourceKindName | null;
  mode: ResourceEditorMode | null;
  namespace: string | null;
  name: string | null;
}

export interface ManifestRouteState {
  kind: ManagedResourceKindName | null;
  namespace: string | null;
  name: string | null;
  source: "draft" | "resource";
}

function trimOrNull(value: string | null): string | null {
  const trimmed = value?.trim() ?? "";
  return trimmed.length > 0 ? trimmed : null;
}

export function readResourceEditorRouteState(search = window.location.search): {
  kind: ManagedResourceKindName | null;
  mode: ResourceEditorMode | null;
  namespace: string | null;
  name: string | null;
} {
  const params = new URLSearchParams(search);
  const rawKind = params.get("kind");
  const mode = params.get("mode") as ResourceEditorMode | null;

  return {
    kind: isManagedResourceKindName(rawKind) ? rawKind : null,
    mode: mode === "create" || mode === "edit" ? mode : null,
    namespace: trimOrNull(params.get("namespace")),
    name: trimOrNull(params.get("name")),
  };
}

export function readManifestRouteState(
  search = window.location.search,
): ManifestRouteState {
  const params = new URLSearchParams(search);
  const rawKind = params.get("kind");
  const source = params.get("source");

  return {
    kind: isManagedResourceKindName(rawKind) ? rawKind : null,
    namespace: trimOrNull(params.get("namespace")),
    name: trimOrNull(params.get("name")),
    source: source === "draft" ? "draft" : "resource",
  };
}

export function buildResourceEditorUrl(params: {
  kind: ManagedResourceKindName;
  mode: ResourceEditorMode;
  namespace?: string | null;
  name?: string | null;
}): string {
  const search = new URLSearchParams({
    kind: params.kind,
    mode: params.mode,
  });

  if (params.namespace && params.namespace.trim().length > 0) {
    search.set("namespace", params.namespace.trim());
  }

  if (params.name && params.name.trim().length > 0) {
    search.set("name", params.name.trim());
  }

  return `${workspaceRoutes.resources}?${search.toString()}`;
}

export function buildManifestPreviewUrl(params: {
  kind: ManagedResourceKindName;
  namespace: string;
  name: string;
  source?: "draft" | "resource";
}): string {
  const search = new URLSearchParams({
    kind: params.kind,
    namespace: params.namespace.trim(),
    name: params.name.trim(),
  });

  if (params.source === "draft") {
    search.set("source", "draft");
  }

  return `${workspaceRoutes.manifests}?${search.toString()}`;
}

export function manifestPreviewStorageKey(params: {
  kind: ManagedResourceKindName;
  namespace: string;
  name: string;
}): string {
  return `hiveplane:manifest-preview:${params.kind}:${params.namespace.trim()}/${params.name.trim()}`;
}
