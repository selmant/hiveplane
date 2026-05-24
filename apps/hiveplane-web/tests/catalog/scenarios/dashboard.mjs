import { mockScenario, catalogOnlyScenario, viewportLabel } from "./shared.mjs";

const dashboardShellScenarios = [
  {
    id: "dashboard-nav-desktop",
    title: "keeps dashboard navigation visible on the default viewport",
    tags: ["dashboard", "navigation", "desktop"],
    viewport: "desktop",
    expectedResult:
      "The shell navigation remains visible and the sign-out button stays accessible.",
    edgeCondition:
      "Completes dashboard shell coverage on the default viewport instead of only narrow layouts.",
  },
  {
    id: "dashboard-nav-mobile",
    title: "keeps dashboard navigation visible on a narrow viewport",
    tags: ["dashboard", "mobile", "navigation"],
    viewport: "mobile",
    expectedResult:
      "The shell navigation remains visible and the sign-out button stays accessible.",
    edgeCondition:
      "Protects the mobile layout from collapsing key workspace entry points.",
  },
  {
    id: "dashboard-tablet-viewport",
    title: "keeps dashboard cards and navigation usable on tablet viewport",
    tags: ["dashboard", "tablet", "navigation"],
    viewport: "mobile",
    expectedResult:
      "The dashboard heading, shell navigation, and summary cards remain visible together.",
    edgeCondition:
      "Uses the existing narrow viewport fixture until the runtime supports a dedicated tablet size.",
  },
];

const dashboardHistoryCostScenarios = [
  {
    id: "dashboard-history-cost-zero",
    title: "renders $0.00 when the last run cost is zero",
    params: { value: 0, expected: "$0.00" },
    preconditions: ["The recent-history item has lastRunCostUsd set to 0."],
    expectedResult: "The cost displays as $0.00 rather than blank or missing.",
    edgeCondition: "Ensures zero-cost runs are not hidden or treated as null.",
  },
  {
    id: "dashboard-history-cost-high",
    title: "renders a high dollar cost correctly in the history card",
    params: { value: 999.99, expected: "$999.99" },
    preconditions: [
      "The recent-history item has lastRunCostUsd set to 999.99.",
    ],
    expectedResult: "The cost displays as $999.99.",
    edgeCondition:
      "Validates formatting for large cost values near the upper boundary.",
  },
  {
    id: "dashboard-history-cost-null",
    title: "renders not available when the last run cost is null",
    params: { value: null, expected: "Not available" },
    preconditions: ["The recent-history item has lastRunCostUsd set to null."],
    expectedResult:
      "The cost displays as Not available instead of crashing or showing NaN.",
    edgeCondition:
      "Documents the null-cost summary state returned by the hosted read model.",
  },
];

const dashboardAuditOutcomeScenarios = [
  {
    outcome: "succeeded",
    title: "renders a succeeded audit event outcome visibly",
    expectedResult: "The succeeded outcome label is visible.",
    edgeCondition:
      "Covers the default successful outcome explicitly instead of only error outcomes.",
  },
  {
    outcome: "failed",
    title: "renders a failed audit event outcome visibly",
    expectedResult: "The failed outcome label is visible.",
    edgeCondition:
      "Ensures failure outcomes are surfaced clearly to the owner.",
  },
  {
    outcome: "denied",
    title: "renders a denied audit event outcome visibly",
    expectedResult: "The denied outcome label is visible.",
    edgeCondition:
      "Covers access-denied events which indicate policy enforcement.",
  },
];

const dashboardNavRoutes = [
  { label: "Dashboard", matcher: "/" },
  { label: "Resources", matcher: "/resources" },
  { label: "Bootstrap", matcher: "/bootstrap" },
  { label: "Quotas", matcher: "/quotas" },
  { label: "History", matcher: "/history" },
  { label: "Audit", matcher: "/audit" },
];

const dashboardLoadingOrderScenarios = [
  {
    id: "dashboard-loading-order-cluster-last",
    title:
      "keeps company, history, and audit visible while cluster status is still loading",
    params: { delayedCard: "cluster" },
    expectedResult:
      "Loaded cards remain visible while the cluster card shows its loading state, then the cluster summary appears once the delayed response resolves.",
    edgeCondition:
      "Validates that one slow query does not block the rest of the dashboard grid.",
  },
  {
    id: "dashboard-loading-order-history-last",
    title:
      "keeps company, cluster, and audit visible while recent history is still loading",
    params: { delayedCard: "history" },
    expectedResult:
      "Loaded cards remain visible while the history card shows its loading state, then the history summary appears once the delayed response resolves.",
    edgeCondition:
      "Checks loading-order independence on the activity-card path as well as summary cards.",
  },
];

export const dashboardScenarios = [
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `dashboard-default-${viewport}`,
      title: `renders the default dashboard on ${viewportLabel(viewport)}`,
      domain: "dashboard",
      tier: "tier-2-regression",
      tags: ["dashboard", "navigation", viewport],
      route: "/",
      viewport,
      template: "dashboard-default",
      preconditions: ["The owner is already authenticated before loading `/`."],
      steps: [
        "Open the dashboard with a signed-in session.",
        "Wait for the company, cluster, history, and audit queries to settle.",
      ],
      expectedResult:
        "All four dashboard regions render their primary summary cards with fixture data.",
      edgeCondition:
        "Also checks that the signed-in shell stays usable on both desktop and mobile layouts.",
    }),
  ),
  mockScenario({
    id: "dashboard-company-error",
    title:
      "renders the company card error state when `/v1/companies/current` fails",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "error-state"],
    route: "/",
    template: "dashboard-company-error",
    preconditions: [
      "The owner session is valid, but the company route returns a server error.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Allow the company lookup to fail.",
    ],
    expectedResult:
      "The company card shows the dashboard error state with the hosted message.",
    edgeCondition:
      "Leaves the rest of the dashboard surface intact so partial-card failures stay visible.",
  }),
  mockScenario({
    id: "dashboard-company-empty",
    title:
      "shows the company empty state when the hosted company route returns no body",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "empty-state"],
    route: "/",
    template: "dashboard-company-empty",
    preconditions: [
      "The owner session is valid, but the company route returns no JSON payload.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Let the company query resolve without data.",
    ],
    expectedResult:
      "The company card enters its explicit empty state instead of crashing.",
    edgeCondition:
      "Documents how the UI behaves when the hosted route responds successfully but omits the company record.",
  }),
  mockScenario({
    id: "dashboard-cluster-empty",
    title: "shows the empty cluster card when no cluster record is returned",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "empty-state"],
    route: "/",
    template: "dashboard-cluster-empty",
    preconditions: ["The cluster query resolves without a JSON body."],
    steps: [
      "Open the dashboard while signed in.",
      "Let the cluster query resolve to an empty response.",
    ],
    expectedResult:
      "The cluster section shows the explicit no-cluster empty state instead of a broken card.",
    edgeCondition:
      "Separates missing cluster data from cluster route failures.",
  }),
  mockScenario({
    id: "dashboard-cluster-error",
    title:
      "shows the cluster card error state when the current-cluster route fails",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "error-state"],
    route: "/",
    template: "dashboard-cluster-error",
    preconditions: [
      "The current-cluster route returns a hosted error response.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Allow the cluster lookup to fail.",
    ],
    expectedResult: "The cluster region renders its error state.",
    edgeCondition:
      "Ensures cluster visibility issues do not hide the rest of the dashboard.",
  }),
  ...["stale", "pending"].map((health) =>
    mockScenario({
      id: `dashboard-cluster-${health}`,
      title: `renders the ${health} cluster health tone`,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: ["dashboard", "cluster", "state"],
      route: "/",
      template: "dashboard-cluster-health",
      params: { health },
      preconditions: [
        "The owner session is valid and the cluster route succeeds.",
      ],
      steps: [
        "Open the dashboard while signed in.",
        `Return a cluster with \`${health}\` connection health.`,
      ],
      expectedResult:
        "The cluster status card maps the health value to the expected pill label.",
      edgeCondition:
        "Covers non-happy-path cluster states that matter operationally to owners.",
    }),
  ),
  mockScenario({
    id: "dashboard-history-empty",
    title: "renders the recent-history empty state when no summaries exist",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "empty-state", "history"],
    route: "/",
    template: "dashboard-history-empty",
    preconditions: ["The recent-history route succeeds with zero rows."],
    steps: [
      "Open the dashboard while signed in.",
      "Resolve the recent history query with an empty collection.",
    ],
    expectedResult: "The recent history card shows its zero-run empty copy.",
    edgeCondition:
      "Prevents blank sections when the cluster has not reported any task summaries yet.",
  }),
  mockScenario({
    id: "dashboard-history-error",
    title:
      "renders the recent-history error state when the history route fails",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "error-state", "history"],
    route: "/",
    template: "dashboard-history-error",
    preconditions: ["The recent-history query returns a hosted error."],
    steps: [
      "Open the dashboard while signed in.",
      "Allow the recent history query to fail.",
    ],
    expectedResult: "The recent history section shows its error state.",
    edgeCondition:
      "Confirms a read-model outage surfaces clearly without affecting the other cards.",
  }),
  mockScenario({
    id: "dashboard-audit-empty",
    title: "renders the recent-audit empty state when no events exist",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "empty-state", "audit"],
    route: "/",
    template: "dashboard-audit-empty",
    preconditions: ["The recent-audit route succeeds with zero events."],
    steps: [
      "Open the dashboard while signed in.",
      "Resolve the recent audit query with an empty collection.",
    ],
    expectedResult: "The recent audit card shows the empty-state copy.",
    edgeCondition:
      "Keeps the dashboard meaningful even before any owner or cluster activity has been recorded.",
  }),
  mockScenario({
    id: "dashboard-audit-error",
    title: "renders the recent-audit error state when the audit route fails",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "error-state", "audit"],
    route: "/",
    template: "dashboard-audit-error",
    preconditions: ["The recent-audit route returns a hosted error."],
    steps: [
      "Open the dashboard while signed in.",
      "Allow the recent audit query to fail.",
    ],
    expectedResult: "The recent audit card enters the error state.",
    edgeCondition:
      "Separates audit-read failures from the rest of the dashboard shell.",
  }),
  mockScenario({
    id: "dashboard-all-cards-empty",
    title:
      "handles concurrent empty states across company-adjacent dashboard cards",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "empty-state"],
    route: "/",
    template: "dashboard-all-cards-empty",
    preconditions: [
      "Company data exists, but cluster, history, and audit all resolve empty.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Resolve cluster, recent history, and recent audit with no data.",
    ],
    expectedResult:
      "The shell remains stable while each empty card renders its own explanatory copy.",
    edgeCondition:
      "Exercises simultaneous no-data states rather than isolated card conditions.",
  }),
  ...dashboardShellScenarios.map((entry) =>
    mockScenario({
      id: entry.id,
      title: entry.title,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: entry.tags,
      route: "/",
      viewport: entry.viewport,
      template: "dashboard-nav",
      preconditions: [
        "The owner is signed in and the dashboard loads successfully.",
      ],
      steps: [
        "Open the dashboard with the configured viewport coverage.",
        "Inspect the shell navigation and topbar actions.",
      ],
      expectedResult: entry.expectedResult,
      edgeCondition: entry.edgeCondition,
    }),
  ),
  mockScenario({
    id: "dashboard-cluster-unknown-version",
    title:
      "renders unknown version placeholders when cluster versions are missing",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "cluster", "state"],
    route: "/",
    template: "dashboard-cluster-unknown-version",
    preconditions: [
      "The cluster route returns null Kubernetes and operator versions.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Resolve the cluster route with missing version fields.",
    ],
    expectedResult:
      "The cluster card shows `unknown / unknown` rather than crashing.",
    edgeCondition:
      "Documents resilience when operators have not yet reported version metadata.",
  }),
  mockScenario({
    id: "dashboard-multiple-history-items",
    title: "renders all history items when multiple task summaries exist",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "history", "state"],
    route: "/",
    template: "dashboard-multiple-history-items",
    preconditions: ["The recent-history route returns three task summaries."],
    steps: [
      "Open the dashboard while signed in.",
      "Resolve the recent history query with three distinct task items.",
    ],
    expectedResult:
      "All three task names are visible in the recent history card.",
    edgeCondition:
      "Confirms the dashboard renders multi-row history rather than only the first item.",
  }),
  mockScenario({
    id: "dashboard-long-company-name",
    title: "renders a very long company display name without layout breakage",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "company", "state"],
    route: "/",
    template: "dashboard-long-company-name",
    preconditions: ["The company route returns a 120-character display name."],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the company card for the long name.",
    ],
    expectedResult:
      "The long company name renders without breaking the layout.",
    edgeCondition:
      "Guards against overflow or truncation hiding critical company identity.",
  }),
  mockScenario({
    id: "dashboard-company-special-slug",
    title: "renders company slugs with special characters on the dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "company", "state"],
    route: "/",
    template: "dashboard-company-special-slug",
    preconditions: [
      "The company route returns a slug containing dots, hyphens, and plus signs.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the company card for the slug value.",
    ],
    expectedResult:
      "The slug renders verbatim inside the company summary card.",
    edgeCondition:
      "Protects identifier rendering when owners use punctuation-heavy company slugs.",
  }),
  ...dashboardHistoryCostScenarios.map((entry) =>
    mockScenario({
      id: entry.id,
      title: entry.title,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: ["dashboard", "history", "state"],
      route: "/",
      template: "dashboard-history-cost",
      params: entry.params,
      preconditions: entry.preconditions,
      steps: [
        "Open the dashboard while signed in.",
        "Inspect the recent history card cost column.",
      ],
      expectedResult: entry.expectedResult,
      edgeCondition: entry.edgeCondition,
    }),
  ),
  mockScenario({
    id: "dashboard-history-duration-zero",
    title: "renders 0s duration when the last run completed instantly",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "history", "state"],
    route: "/",
    template: "dashboard-history-duration-zero",
    preconditions: [
      "The recent-history item has lastRunDurationSecs set to 0.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the recent history card duration column.",
    ],
    expectedResult: "The duration displays as 0s.",
    edgeCondition:
      "Prevents blank or misleading duration when the run finished instantly.",
  }),
  mockScenario({
    id: "dashboard-history-duration-long",
    title: "renders a long duration correctly for a 1-hour task run",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "history", "state"],
    route: "/",
    template: "dashboard-history-duration-long",
    preconditions: [
      "The recent-history item has lastRunDurationSecs set to 3600.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the recent history card duration column.",
    ],
    expectedResult: "The duration displays as 60m or 1h.",
    edgeCondition:
      "Confirms large durations are formatted readably rather than raw seconds.",
  }),
  ...dashboardAuditOutcomeScenarios.map((entry) =>
    mockScenario({
      id: `dashboard-audit-outcome-${entry.outcome}`,
      title: entry.title,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: ["dashboard", "audit", "state"],
      route: "/",
      template: "dashboard-audit-outcome",
      params: { outcome: entry.outcome },
      preconditions: [
        `The audit events contain an event with outcome set to ${entry.outcome}.`,
      ],
      steps: [
        "Open the dashboard while signed in.",
        `Inspect the recent audit card for the ${entry.outcome} outcome.`,
      ],
      expectedResult: entry.expectedResult,
      edgeCondition: entry.edgeCondition,
    }),
  ),
  mockScenario({
    id: "dashboard-multiple-errors",
    title:
      "renders all error states when company, cluster, and history routes fail simultaneously",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "error-state"],
    route: "/",
    template: "dashboard-multiple-errors",
    preconditions: [
      "Company, cluster, and recent-history routes all return server errors.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Allow all three routes to fail.",
    ],
    expectedResult: "All three error messages are visible simultaneously.",
    edgeCondition:
      "Exercises concurrent failure isolation across multiple dashboard regions.",
  }),
  mockScenario({
    id: "dashboard-company-id-display",
    title: "displays the company slug or ID somewhere on the dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "company", "state"],
    route: "/",
    template: "dashboard-company-id-display",
    preconditions: [
      "The company route returns the default fixture with slug acme.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the company card for the slug or ID.",
    ],
    expectedResult: "The company slug acme is visible on the dashboard.",
    edgeCondition:
      "Confirms the company identifier is exposed for operational context.",
  }),
  mockScenario({
    id: "dashboard-cluster-registration-date",
    title: "displays the cluster registration date on the dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "cluster", "state"],
    route: "/",
    template: "dashboard-cluster-registration-date",
    preconditions: [
      "The cluster route returns the default fixture with a known registered_at.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the cluster card for the registration date.",
    ],
    expectedResult:
      "The registration date from the cluster fixture is rendered.",
    edgeCondition:
      "Verifies that temporal cluster metadata is surfaced to owners.",
  }),
  mockScenario({
    id: "dashboard-cluster-namespace-display",
    title: "displays the cluster namespace on the dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "cluster", "state"],
    route: "/",
    template: "dashboard-cluster-namespace-display",
    preconditions: ["The cluster route returns the default fixture."],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the cluster card for the namespace.",
    ],
    expectedResult: "The namespace hiveplane-system is visible.",
    edgeCondition:
      "Confirms the target namespace is displayed for operational clarity.",
  }),
  mockScenario({
    id: "dashboard-cluster-healthy",
    title: "renders the healthy cluster status pill on the default dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "cluster", "state"],
    route: "/",
    template: "dashboard-cluster-healthy",
    preconditions: ["The cluster route returns the default healthy fixture."],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the cluster card for the health status.",
    ],
    expectedResult:
      "A Connected or Healthy label is visible on the cluster card.",
    edgeCondition: "Covers the happy-path cluster health state explicitly.",
  }),
  mockScenario({
    id: "dashboard-cluster-stale-old-heartbeat",
    title: "renders stale status when the cluster heartbeat is very old",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "cluster", "state"],
    route: "/",
    template: "dashboard-cluster-stale-old-heartbeat",
    preconditions: [
      "The cluster route returns a stale connection health with an old heartbeat.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Inspect the cluster card for a stale status indicator.",
    ],
    expectedResult: "The cluster card shows the Heartbeat stale label.",
    edgeCondition:
      "Exercises a realistic stale-heartbeat scenario with a deliberately old timestamp.",
  }),
  mockScenario({
    id: "dashboard-heading-landmark",
    title: "renders the main heading landmark on the dashboard",
    domain: "dashboard",
    tier: "tier-3-matrix",
    tags: ["dashboard", "a11y"],
    route: "/",
    template: "dashboard-heading-landmark",
    preconditions: [
      "The owner is signed in and the dashboard loads successfully.",
    ],
    steps: [
      "Open the dashboard while signed in.",
      "Check for a level-1 heading element.",
    ],
    expectedResult: "An h1 heading containing the dashboard title is present.",
    edgeCondition:
      "Validates basic accessibility landmark structure on the main page.",
  }),
  ...dashboardNavRoutes.map(({ label, matcher }) => {
    return mockScenario({
      id: `dashboard-nav-active-state-${label.toLowerCase()}`,
      title: `navigates to ${matcher} when the ${label} nav item is clicked`,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: ["dashboard", "navigation"],
      route: "/",
      template: "dashboard-nav-to-route",
      params: { label, matcher },
      preconditions: [
        "The owner is signed in and the dashboard loads successfully.",
      ],
      steps: [
        "Open the dashboard while signed in.",
        `Click the ${label} navigation item.`,
      ],
      expectedResult: `The URL changes to match ${matcher}.`,
      edgeCondition:
        "Confirms shell navigation links route correctly from the dashboard.",
    });
  }),
  ...dashboardLoadingOrderScenarios.map((entry) =>
    mockScenario({
      id: entry.id,
      title: entry.title,
      domain: "dashboard",
      tier: "tier-3-matrix",
      tags: ["dashboard", "loading", "state"],
      route: "/",
      template: "dashboard-loading-order",
      params: entry.params,
      preconditions: [
        "One dashboard card query is delayed while the others resolve normally.",
      ],
      steps: [
        "Open the dashboard while signed in.",
        "Observe the loaded cards before the delayed query resolves.",
        "Let the delayed query finish and inspect the final card state.",
      ],
      expectedResult: entry.expectedResult,
      edgeCondition: entry.edgeCondition,
    }),
  ),
  catalogOnlyScenario({
    id: "dashboard-company-slug-mismatch",
    title: "highlights inconsistent company slug and company id data",
    domain: "dashboard",
    tags: ["dashboard", "catalog-only"],
    route: "/",
    template: "catalog-only",
    preconditions: [
      "The company route returns mismatched or stale display metadata.",
    ],
    steps: ["Open the dashboard and inspect the company card."],
    expectedResult:
      "The UI should expose the data mismatch in a recoverable way.",
    edgeCondition:
      "Catalog-only until the product defines how to represent cross-record inconsistencies.",
  }),
  catalogOnlyScenario({
    id: "dashboard-loading-skeleton",
    title: "documents the loading skeleton state before queries resolve",
    domain: "dashboard",
    tags: ["dashboard", "catalog-only", "loading"],
    route: "/",
    template: "catalog-only",
    preconditions: [
      "The dashboard queries are in-flight and have not yet resolved.",
    ],
    steps: ["Open the dashboard and observe the loading state."],
    expectedResult:
      "Skeleton placeholders or loading indicators are visible for each card.",
    edgeCondition:
      "Catalog-only until loading-skeleton assertions are feasible in the test harness.",
  }),
  catalogOnlyScenario({
    id: "dashboard-websocket-live-update",
    title: "documents real-time cluster status updates via WebSocket",
    domain: "dashboard",
    tags: ["dashboard", "catalog-only", "realtime"],
    route: "/",
    template: "catalog-only",
    preconditions: [
      "A WebSocket connection delivers live cluster health changes.",
    ],
    steps: [
      "Open the dashboard and observe cluster status updating in real time.",
    ],
    expectedResult: "The cluster card updates without a full page reload.",
    edgeCondition:
      "Catalog-only until WebSocket mocking is supported in the test infrastructure.",
  }),
];
