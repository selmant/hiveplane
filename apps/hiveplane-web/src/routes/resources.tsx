import { useLocation, useSearch } from "wouter";

import { AppShell } from "../features/layout/AppShell";
import { ResourceEditorPage } from "../features/resources/ResourceEditorPage";
import { ResourceIndexPage } from "../features/resources/ResourceIndexPage";
import {
  buildManifestPreviewUrl,
  buildResourceEditorUrl,
  readResourceEditorRouteState,
} from "../features/resources/resourceRoutes";
import { useAppContext } from "../lib/AppContext";
import { workspaceRoutes } from "../lib/routes";

export function ResourcesRoute() {
  const { session } = useAppContext();
  const [, navigate] = useLocation();
  const search = useSearch();
  const routeState = readResourceEditorRouteState(search);
  const taskCreateBlocked =
    routeState.kind === "AgentTask" && routeState.mode === "create";

  return (
    <AppShell
      pageDescription={
        routeState.mode
          ? "Manage the spec of an existing desired-state declaration, or author a new one."
          : "Desired-state Agent declarations. Each entry tells the hiveplane operator what container, model, and security profile to provision."
      }
      pageEyebrow="Resources"
      pageTitle={
        routeState.mode
          ? routeState.mode === "create"
            ? "New Agent"
            : "Resource editor"
          : "Resources"
      }
    >
      {taskCreateBlocked ? (
        <section className="state-card state-card-empty">
          <p className="state-eyebrow">Generated resource</p>
          <h2>AgentTasks are created by Agents.</h2>
          <p>
            The frontend can inspect and manage existing task records, but new
            tasks are produced by agent runtime flows.
          </p>
          <button
            className="secondary-button"
            type="button"
            onClick={() => navigate(workspaceRoutes.resources)}
          >
            Back to resources
          </button>
        </section>
      ) : routeState.kind && routeState.mode ? (
        <ResourceEditorPage
          companyId={session.company_id}
          kind={routeState.kind}
          mode={routeState.mode}
          namespace={routeState.namespace}
          name={routeState.name}
          onNavigate={navigate}
        />
      ) : (
        <ResourceIndexPage
          companyId={session.company_id}
          onCreateResource={(kind) =>
            navigate(buildResourceEditorUrl({ kind, mode: "create" }))
          }
          onEditResource={(kind, namespace, name) =>
            navigate(
              buildResourceEditorUrl({ kind, mode: "edit", namespace, name }),
            )
          }
          onPreviewResource={(kind, namespace, name) =>
            navigate(buildManifestPreviewUrl({ kind, namespace, name }))
          }
        />
      )}
    </AppShell>
  );
}
