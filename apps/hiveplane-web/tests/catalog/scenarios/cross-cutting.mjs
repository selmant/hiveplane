import {
  mockScenario,
  catalogOnlyScenario,
  viewportLabel,
  resourceKinds,
} from "./shared.mjs";

const shellRouteScenarios = [
  {
    id: "dashboard",
    route: "/",
    navLabel: "Dashboard",
    heading: "Control plane dashboard",
    shellHeading: "Operate the company workspace from a single browser frame.",
  },
  {
    id: "resources",
    route: "/resources",
    navLabel: "Resources",
    heading: "Resource browser",
    shellHeading: "Browse desired state for all five managed kinds.",
  },
  {
    id: "bootstrap",
    route: "/bootstrap",
    navLabel: "Bootstrap",
    heading: "Bootstrap bundle",
    shellHeading:
      "Edit the install inputs, generate the bundle, and download the archive.",
  },
  {
    id: "quotas",
    route: "/quotas",
    directRoute: "/quotas?namespace=default&name=agent-a",
    navLabel: "Quotas",
    heading: "Quota management",
    shellHeading: "Inspect runtime usage and update Agent budget settings.",
  },
  {
    id: "history",
    route: "/history",
    navLabel: "History",
    heading: "History",
    shellHeading: "Review recent executions and task-scoped run history.",
  },
  {
    id: "audit",
    route: "/audit",
    navLabel: "Audit",
    heading: "Audit log",
    shellHeading:
      "Inspect the hosted audit trail for API writes and runtime events.",
  },
  {
    id: "manifests",
    route: "/manifests",
    directRoute: "/manifests?kind=AgentTask&namespace=default&name=task-a",
    navLabel: "Manifests",
    heading: "Manifest preview",
    shellHeading: "Render and download manifest output from the workspace.",
  },
];

const shellPagesForEmail = shellRouteScenarios.filter((scenario) =>
  ["resources", "quotas", "audit"].includes(scenario.id),
);

const mobileWorkspaceRoutes = shellRouteScenarios.filter(
  (scenario) => scenario.id !== "manifests",
);

const routeEdgeScenarios = [
  {
    id: "dashboard-extra-query",
    route: "/?tab=overview",
    heading: "Control plane dashboard",
    template: "cross-route-extra-query",
  },
  {
    id: "resource-create-extra-query",
    route: "/resources?kind=AgentTask&mode=create&tab=notes",
    heading: "Create Tasks",
    template: "cross-route-extra-query",
  },
  {
    id: "resource-edit-extra-query",
    route:
      "/resources?kind=AgentTask&mode=edit&namespace=default&name=task-a&tab=notes",
    heading: "Edit Tasks",
    template: "cross-route-extra-query",
  },
  {
    id: "quota-extra-query",
    route: "/quotas?namespace=default&name=agent-a&tab=usage&source=dashboard",
    heading: "Inspect runtime usage and update Agent budget settings.",
    detailText: "Revision-backed quota state for default/agent-a.",
    template: "cross-route-extra-query",
  },
  {
    id: "manifest-trimmed-query",
    route:
      "/manifests?kind=AgentTask&namespace=%20default%20&name=%20task-a%20&source=draft&tab=preview",
    heading: "AgentTask default/task-a",
    detailText: "Saved resource",
    template: "cross-route-extra-query",
  },
];

function resourceDeepLinkScenarios(kind) {
  return [
    mockScenario({
      id: `cross-resource-create-${kind.kind.toLowerCase()}`,
      title: `deep-links into the ${kind.label.toLowerCase()} create route`,
      domain: "cross-cutting",
      tier: "tier-2-regression",
      tags: ["navigation", "resources", "create"],
      route: kind.createRoute,
      template: "cross-resource-create-deep-link",
      params: { kind: kind.kind },
      preconditions: ["The owner is already authenticated."],
      steps: [`Open the ${kind.label.toLowerCase()} create route directly.`],
      expectedResult: `The ${kind.label.toLowerCase()} editor loads in create mode.`,
      edgeCondition:
        "Protects bookmarkable deep links into the desired-resource create flow.",
    }),
    mockScenario({
      id: `cross-resource-edit-${kind.kind.toLowerCase()}`,
      title: `deep-links into the ${kind.label.toLowerCase()} editor`,
      domain: "cross-cutting",
      tier: "tier-2-regression",
      tags: ["navigation", "resources", "edit"],
      route: kind.editRoute,
      template: "cross-resource-edit-deep-link",
      params: { kind: kind.kind },
      preconditions: [
        "The selected resource exists and the owner is already authenticated.",
      ],
      steps: [`Open the ${kind.label.toLowerCase()} edit route directly.`],
      expectedResult: `The ${kind.label.toLowerCase()} editor loads with the current resource selected.`,
      edgeCondition:
        "Protects bookmarkable deep links into the desired-resource edit flow.",
    }),
    mockScenario({
      id: `cross-resource-manifest-${kind.kind.toLowerCase()}`,
      title: `deep-links into the ${kind.label.toLowerCase()} manifest preview`,
      domain: "cross-cutting",
      tier: "tier-2-regression",
      tags: ["navigation", "resources", "manifest"],
      route: kind.manifestRoute,
      template: "cross-resource-manifest-deep-link",
      params: { kind: kind.kind },
      preconditions: [
        "The selected resource exists and the owner is already authenticated.",
      ],
      steps: [
        `Open the ${kind.label.toLowerCase()} manifest preview route directly.`,
      ],
      expectedResult:
        "The manifest preview loads without first visiting the resource index.",
      edgeCondition:
        "Validates owner-friendly direct links into rendered YAML views.",
    }),
  ];
}

function shellStateScenarios(action) {
  return shellRouteScenarios.map((route) =>
    mockScenario({
      id: `cross-shell-${action}-${route.id}`,
      title:
        action === "active"
          ? `keeps the ${route.navLabel.toLowerCase()} shell entry active`
          : action === "refresh"
            ? `survives refresh on the ${route.navLabel.toLowerCase()} route`
            : `returns to dashboard from the ${route.navLabel.toLowerCase()} route`,
      domain: "cross-cutting",
      tier: "tier-2-regression",
      tags: ["navigation", action, route.id],
      route:
        action === "back" && route.directRoute
          ? route.route
          : (route.directRoute ?? route.route),
      template:
        action === "active"
          ? "cross-shell-route-active"
          : action === "refresh"
            ? "cross-shell-route-refresh"
            : "cross-shell-route-back",
      params: {
        route:
          action === "back" && route.directRoute
            ? route.route
            : (route.directRoute ?? route.route),
        navRoute: route.route,
        navLabel: route.navLabel,
        heading: route.heading,
        shellHeading: route.shellHeading,
      },
      preconditions: ["The owner is authenticated and the shell is available."],
      steps:
        action === "active"
          ? ["Open the route directly and inspect the shell navigation state."]
          : action === "refresh"
            ? ["Open the route directly and refresh the browser."]
            : [
                "Open the dashboard, navigate to the route with the shell, then use browser back.",
              ],
      expectedResult:
        action === "active"
          ? "The matching shell entry is marked active and the page content is visible."
          : action === "refresh"
            ? "The route reloads in place and still shows the same page content."
            : "Browser back returns to the dashboard while the previous route remains in history.",
      edgeCondition:
        action === "active"
          ? "Covers shared shell navigation state across the main workspace pages."
          : action === "refresh"
            ? "Exercises browser reload behavior on route-driven pages."
            : "Exercises browser back behavior after shell navigation pushes history state.",
    }),
  );
}

function mobileShellStateScenarios(action) {
  return mobileWorkspaceRoutes.map((route) =>
    mockScenario({
      id: `cross-shell-mobile-${action}-${route.id}`,
      title:
        action === "active"
          ? `keeps the ${route.navLabel.toLowerCase()} shell entry active on ${viewportLabel("mobile")}`
          : `survives refresh on the ${route.navLabel.toLowerCase()} route on ${viewportLabel("mobile")}`,
      domain: "cross-cutting",
      tier: "tier-3-matrix",
      tags: ["navigation", action, route.id, "mobile"],
      route: route.directRoute ?? route.route,
      viewport: "mobile",
      template:
        action === "active"
          ? "cross-shell-route-active"
          : "cross-shell-route-refresh",
      params: {
        route: route.directRoute ?? route.route,
        navRoute: route.route,
        navLabel: route.navLabel,
        heading: route.heading,
        shellHeading: route.shellHeading,
      },
      preconditions: [
        "The owner is authenticated and the shell is available on a narrow viewport.",
      ],
      steps:
        action === "active"
          ? [
              "Open the route directly on mobile and inspect the shell navigation state.",
            ]
          : ["Open the route directly on mobile and refresh the browser."],
      expectedResult:
        action === "active"
          ? "The matching shell entry stays active and the page content remains visible on mobile."
          : "The route reloads in place and still shows the same mobile page content.",
      edgeCondition:
        action === "active"
          ? "Extends per-route shell coverage beyond the single mobile route-crawl scenario."
          : "Exercises route reload behavior on narrow layouts where shell state can regress.",
    }),
  );
}

function sessionEmailScenarios() {
  return shellPagesForEmail.map((route) =>
    mockScenario({
      id: `cross-session-email-${route.id}`,
      title: `shows the signed-in email on the ${route.id} page`,
      domain: "cross-cutting",
      tier: "tier-2-regression",
      tags: ["navigation", "session", route.id],
      route: route.route,
      template: "cross-session-email-visible",
      params: {
        route: route.route,
        navLabel: route.navLabel,
        heading: route.shellHeading,
      },
      preconditions: ["The shell session is authenticated."],
      steps: [`Open the ${route.id} page and inspect the shell session area.`],
      expectedResult:
        "The signed-in email remains visible in the shell session panel.",
      edgeCondition:
        "Confirms session identity remains visible while moving across shell pages.",
    }),
  );
}

function routeEdgeScenario(entry) {
  return mockScenario({
    id: `cross-${entry.id}`,
    title:
      entry.id === "dashboard-extra-query"
        ? "ignores extraneous query parameters on the dashboard route"
        : entry.id === "resource-create-extra-query"
          ? "ignores extra query parameters on the create route"
          : entry.id === "resource-edit-extra-query"
            ? "ignores extra query parameters on the edit route"
            : entry.id === "quota-extra-query"
              ? "ignores extra query parameters on the quota route"
              : "trims whitespace while resolving the manifest route identity",
    domain: "cross-cutting",
    tier: "tier-3-matrix",
    tags: ["navigation", "route-edge", "query-param"],
    route: entry.route,
    template: entry.template,
    params: {
      route: entry.route,
      heading: entry.heading,
    },
    preconditions: ["The owner is already authenticated."],
    steps: [`Open the route at ${entry.route}.`],
    expectedResult: `The page still renders ${entry.heading}.`,
    edgeCondition:
      "Covers a route-parameter edge case that the current app handles safely.",
  });
}

export const crossCuttingScenarios = [
  mockScenario({
    id: "cross-manifest-missing-identity",
    title: "shows the empty manifest state when route identity is incomplete",
    domain: "cross-cutting",
    tier: "tier-2-regression",
    tags: ["navigation", "manifest", "empty-state"],
    route: "/manifests",
    template: "cross-manifest-missing-identity",
    preconditions: ["No resource identity is encoded in the manifest route."],
    steps: ["Open `/manifests` while signed in."],
    expectedResult:
      "The manifest page shows the explicit missing-resource empty state.",
    edgeCondition:
      "Documents route safety when manifest identity query parameters are absent.",
  }),
  ...resourceKinds.flatMap(resourceDeepLinkScenarios),
  ...shellStateScenarios("active"),
  ...shellStateScenarios("refresh"),
  ...mobileShellStateScenarios("active"),
  ...mobileShellStateScenarios("refresh"),
  ...shellStateScenarios("back").filter(
    (scenario) => scenario.id !== "cross-shell-back-dashboard",
  ),
  ...sessionEmailScenarios(),
  ...routeEdgeScenarios.map(routeEdgeScenario),
  mockScenario({
    id: "cross-back-forward-manifest",
    title:
      "preserves browser back-forward navigation between editor and manifest preview",
    domain: "cross-cutting",
    tier: "tier-3-matrix",
    tags: ["navigation", "manifest", "resources"],
    route: "/resources?kind=AgentTask&mode=create",
    template: "cross-back-forward-manifest",
    preconditions: ["The owner can fill a valid task draft and preview it."],
    steps: [
      "Open the task create route.",
      "Preview the draft manifest.",
      "Use browser back, then forward.",
    ],
    expectedResult:
      "Route state follows browser history without losing the manifest preview page.",
    edgeCondition:
      "Exercises the lightweight client-side router plus sessionStorage-backed draft preview state.",
  }),
  mockScenario({
    id: "cross-nav-major-routes-desktop",
    title: "navigates across major workspace routes on desktop",
    domain: "cross-cutting",
    tier: "tier-2-regression",
    tags: ["navigation", "desktop"],
    route: "/",
    viewport: "desktop",
    template: "cross-nav-major-routes",
    preconditions: ["The owner is authenticated and the shell is available."],
    steps: [
      "Open the dashboard.",
      "Use the shell navigation to move through Resources, Bootstrap, Quotas, History, and Audit.",
    ],
    expectedResult:
      "Each route loads and the active shell link updates as navigation changes.",
    edgeCondition:
      "Covers the shared shell navigation path across desktop layout.",
  }),
  mockScenario({
    id: "cross-nav-major-routes-mobile",
    title: "navigates across major workspace routes on mobile",
    domain: "cross-cutting",
    tier: "tier-2-regression",
    tags: ["navigation", "mobile"],
    route: "/",
    viewport: "mobile",
    template: "cross-nav-major-routes",
    preconditions: ["The owner is authenticated and the shell is available."],
    steps: [
      "Open the dashboard on a mobile viewport.",
      "Use the shell navigation to move through Resources, Bootstrap, Quotas, History, and Audit.",
    ],
    expectedResult:
      "Each route loads and the active shell link updates as navigation changes.",
    edgeCondition:
      "Covers the shared shell navigation path across mobile layout.",
  }),
  mockScenario({
    id: "cross-manifest-return-to-workspace",
    title: "returns from manifest preview to the resource workspace route",
    domain: "cross-cutting",
    tier: "tier-3-matrix",
    tags: ["navigation", "manifest", "resources"],
    route: "/manifests?kind=AgentTask&namespace=default&name=task-a",
    template: "cross-manifest-return",
    preconditions: ["The saved-resource manifest preview loads successfully."],
    steps: [
      "Open the manifest preview route.",
      "Use the `Return to workspace` control.",
    ],
    expectedResult:
      "The browser returns to the matching resource editor route.",
    edgeCondition:
      "Protects non-browser-history navigation from manifest preview back into authoring.",
  }),
  mockScenario({
    id: "cross-resource-index-preview-button",
    title: "opens manifest preview from the resource index detail actions",
    domain: "cross-cutting",
    tier: "tier-3-matrix",
    tags: ["navigation", "manifest", "resources"],
    route: "/resources",
    template: "cross-resource-index-preview",
    preconditions: [
      "The resource index contains a selected row for the default kind.",
    ],
    steps: [
      "Open `/resources` while signed in.",
      "Use the `Preview manifest` action from the summary card.",
    ],
    expectedResult:
      "The browser navigates to the saved-resource manifest preview route.",
    edgeCondition:
      "Covers summary-card action wiring rather than direct URL entry.",
  }),
  mockScenario({
    id: "cross-dashboard-to-audit-navigation",
    title: "navigates from dashboard to audit using the shared shell",
    domain: "cross-cutting",
    tier: "tier-3-matrix",
    tags: ["navigation", "dashboard", "audit"],
    route: "/",
    template: "cross-dashboard-to-audit",
    preconditions: [
      "The owner is signed in and the dashboard loads successfully.",
    ],
    steps: ["Open the dashboard.", "Use the shell navigation to open Audit."],
    expectedResult:
      "The audit route loads and the shell updates its active link.",
    edgeCondition:
      "Adds a simple cross-domain route transition beyond the main route crawl scenario.",
  }),
  catalogOnlyScenario({
    id: "cross-history-deep-link-restore",
    title:
      "restores recent-history limit and task lookup from browser history state",
    domain: "cross-cutting",
    tags: ["history", "navigation", "catalog-only"],
    route: "/history",
    template: "catalog-only",
    preconditions: [
      "The product persists history form state in route or history state.",
    ],
    steps: [
      "Open `/history`, change controls, navigate away, and return using browser back.",
    ],
    expectedResult: "The history controls should restore the prior state.",
    edgeCondition:
      "Catalog-only because the current history page stores state only in component memory.",
  }),
];
