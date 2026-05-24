export const tierDescriptions = {
  "tier-1-smoke": "Must-pass smoke coverage for critical user journeys.",
  "tier-2-regression": "High-value regression coverage run by default.",
  "tier-3-matrix": "Generated matrix coverage for edge and state combinations.",
  "tier-4-catalog-only":
    "Documented scenario retained in the catalog without a runnable Playwright case yet.",
};

export const scenarioDomains = [
  {
    domain: "auth",
    title: "Authentication And Session",
    file: "auth.md",
    summary:
      "Owner sign-in, protected-route redirects, session persistence, and sign-out behavior.",
  },
  {
    domain: "dashboard",
    title: "Dashboard",
    file: "dashboard.md",
    summary:
      "Company, cluster, recent history, and recent audit cards with success, empty, and failure states.",
  },
  {
    domain: "resources",
    title: "Resources",
    file: "resources.md",
    summary:
      "Desired-resource browse, editor, manifest preview, create/edit flows, and kind-specific error handling.",
  },
  {
    domain: "bootstrap",
    title: "Bootstrap",
    file: "bootstrap.md",
    summary:
      "Bundle settings defaults, generation, download, and supporting cluster/company state handling.",
  },
  {
    domain: "quotas",
    title: "Quotas",
    file: "quotas.md",
    summary:
      "Agent quota lookup, mutation, validation, and runtime budget visibility.",
  },
  {
    domain: "history",
    title: "History",
    file: "history.md",
    summary:
      "Recent execution summaries and task-scoped history lookup behavior.",
  },
  {
    domain: "audit",
    title: "Audit",
    file: "audit.md",
    summary:
      "Audit filtering, zero-result states, payload summaries, and hosted API failures.",
  },
  {
    domain: "cross-cutting",
    title: "Cross-Cutting Navigation",
    file: "cross-cutting.md",
    summary:
      "Deep links, browser navigation, shared route state, and shell navigation behavior.",
  },
];

export const resourceKinds = [
  {
    kind: "Agent",
    label: "Agents",
    singular: "Agent",
    collectionRoute: "/resources",
    createRoute: "/resources?kind=Agent&mode=create",
    editRoute:
      "/resources?kind=Agent&mode=edit&namespace=default&name=assistant-agent",
    manifestRoute:
      "/manifests?kind=Agent&namespace=default&name=assistant-agent",
  },
  {
    kind: "AgentTask",
    label: "Tasks",
    singular: "AgentTask",
    collectionRoute: "/resources",
    createRoute: "/resources?kind=AgentTask&mode=create",
    editRoute:
      "/resources?kind=AgentTask&mode=edit&namespace=default&name=task-a",
    manifestRoute: "/manifests?kind=AgentTask&namespace=default&name=task-a",
  },
];

export function defineScenario({
  id,
  title,
  domain,
  tier,
  tags,
  route,
  viewport = "desktop",
  template,
  params = {},
  preconditions,
  steps,
  expectedResult,
  edgeCondition,
  project = null,
  mockable = false,
  kind = null,
}) {
  return {
    id,
    title,
    domain,
    tier,
    tags,
    route,
    viewport,
    template,
    params,
    preconditions,
    steps,
    expectedResult,
    edgeCondition,
    project,
    mockable,
    kind,
  };
}

export function mockScenario(meta) {
  return defineScenario({
    project: "mocked-chromium",
    mockable: true,
    ...meta,
  });
}

export function demoScenario(meta) {
  return defineScenario({
    project: "demo-chromium",
    mockable: false,
    ...meta,
  });
}

export function catalogOnlyScenario(meta) {
  return defineScenario({
    project: null,
    mockable: true,
    tier: "tier-4-catalog-only",
    ...meta,
  });
}

export function viewportLabel(viewport) {
  return viewport === "mobile" ? "mobile" : "desktop";
}

export function resourceId(kind, suffix) {
  return `resources-${kind.kind.toLowerCase()}-${suffix}`;
}

export function resourceName(kind) {
  switch (kind.kind) {
    case "Agent":
      return "assistant-agent";
    case "AgentTask":
      return "task-a";
    default:
      return "resource-a";
  }
}
