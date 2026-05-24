import { demoScenario } from "./shared.mjs";

export const demoScenarios = [
  demoScenario({
    id: "demo-dashboard",
    title: "signs into the hosted demo stack and loads the dashboard",
    domain: "cross-cutting",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "auth", "dashboard"],
    route: "/login",
    template: "demo-dashboard",
    preconditions: [
      "`scripts/demo/seed.sh` has already prepared the hosted demo stack.",
    ],
    steps: [
      "Open `/login` against the hosted demo stack.",
      "Sign in with the demo owner credentials.",
    ],
    expectedResult:
      "The dashboard renders with real hosted company and cluster data.",
    edgeCondition:
      "Provides a browser-level smoke proof that the demo UI and hosted API are wired correctly.",
  }),
  demoScenario({
    id: "demo-resources-manifest",
    title:
      "shows seeded resources and renders a manifest preview against the hosted demo stack",
    domain: "resources",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "resources", "manifest"],
    route: "/resources",
    template: "demo-resources-manifest",
    preconditions: [
      "The demo helper has created a unique Agent, Agent, and AgentTask through real owner routes.",
    ],
    steps: [
      "Open `/resources` after the seed helper runs.",
      "Inspect the created resource and open its manifest preview.",
    ],
    expectedResult:
      "The browser shows real hosted desired-state data and real manifest YAML output.",
    edgeCondition:
      "Provides a full-stack browser proof for the desired-resource and manifest owner routes.",
  }),
  demoScenario({
    id: "demo-quotas",
    title: "shows real quota state for the seeded Agent",
    domain: "quotas",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "quotas"],
    route: "/quotas",
    template: "demo-quotas",
    preconditions: [
      "The demo helper has created and updated a unique Agent through live owner routes.",
    ],
    steps: [
      "Open `/quotas` after the seed helper runs.",
      "Load the seeded Agent by namespace and name.",
    ],
    expectedResult:
      "The quota page shows real desired and runtime state for the seeded agent.",
    edgeCondition:
      "Adds a browser-level check for the hosted quota read model without re-implementing the shell script assertions.",
  }),
  demoScenario({
    id: "demo-history",
    title: "shows real task history for the seeded AgentTask",
    domain: "history",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "history"],
    route: "/history",
    template: "demo-history",
    preconditions: [
      "The demo helper has waited for the seeded task to produce history summaries.",
    ],
    steps: [
      "Open `/history` after the seed helper runs.",
      "Load task history for the seeded AgentTask.",
    ],
    expectedResult:
      "The history page shows real recent and task-scoped execution summaries.",
    edgeCondition:
      "Provides a browser-level read-model check for hosted history visibility.",
  }),
  demoScenario({
    id: "demo-audit",
    title: "shows real audit evidence for seeded resource and quota actions",
    domain: "audit",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "audit"],
    route: "/audit",
    template: "demo-audit",
    preconditions: [
      "The demo helper has created resources and updated quota through live owner routes.",
    ],
    steps: [
      "Open `/audit` after the seed helper runs.",
      "Filter the stream to the seeded agent and owner events.",
    ],
    expectedResult:
      "The audit page shows real owner-resource-write and owner-quota-update evidence.",
    edgeCondition:
      "Adds a browser-level audit visibility check that complements the shell script gate.",
  }),
  demoScenario({
    id: "demo-session-refresh-signout",
    title: "keeps the real hosted session on refresh and signs out cleanly",
    domain: "auth",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "auth", "session"],
    route: "/login",
    template: "demo-session",
    preconditions: ["The hosted demo owner can sign in successfully."],
    steps: [
      "Sign in through the real hosted login page.",
      "Refresh the dashboard, then sign out.",
    ],
    expectedResult:
      "The real hosted session persists across refresh and clears on sign-out.",
    edgeCondition:
      "Provides an end-to-end browser check for the cookie-backed session contract.",
  }),
  // Keep bootstrap last: issuing a live bundle rotates control-plane credentials.
  demoScenario({
    id: "demo-bootstrap",
    title:
      "generates and downloads a bootstrap bundle against the hosted demo stack",
    domain: "bootstrap",
    tier: "tier-1-smoke",
    tags: ["demo", "full-stack", "bootstrap", "download"],
    route: "/bootstrap",
    template: "demo-bootstrap",
    preconditions: [
      "The hosted demo owner can sign in and access the bootstrap route.",
    ],
    steps: [
      "Open `/bootstrap` after signing in.",
      "Submit valid bundle settings and download the resulting archive.",
    ],
    expectedResult:
      "The real hosted demo returns bundle metadata and a downloadable archive.",
    edgeCondition:
      "Confirms the browser path for the canonical seeded demo bundle flow.",
  }),
];
