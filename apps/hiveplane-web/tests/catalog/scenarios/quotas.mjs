import { mockScenario, catalogOnlyScenario } from "./shared.mjs";

export const quotaScenarios = [
  mockScenario({
    id: "quotas-empty-before-load",
    title: "shows the empty state before any Agent is selected",
    domain: "quotas",
    tier: "tier-2-regression",
    tags: ["quotas", "empty-state"],
    route: "/quotas",
    template: "quota-empty",
    preconditions: ["The user has not loaded a agent yet."],
    steps: ["Open `/quotas` while signed in."],
    expectedResult:
      "The page explains that a namespace and agent name are required.",
    edgeCondition:
      "Covers the default quota page state before any lookup is attempted.",
  }),
  mockScenario({
    id: "quotas-load-success",
    title: "loads quota desired and runtime state for a selected agent",
    domain: "quotas",
    tier: "tier-2-regression",
    tags: ["quotas", "load"],
    route: "/quotas",
    template: "quota-load-success",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a` from the picker form.",
    ],
    expectedResult:
      "The page shows the desired revision, runtime stats, and the editable budget form.",
    edgeCondition:
      "Exercises the full happy path for the owner-facing quota route.",
  }),
  mockScenario({
    id: "quotas-load-from-query",
    title: "reads the initial agent selection from quota query parameters",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "query-param"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-load-query",
    preconditions: ["A quota view exists for the agent encoded in the URL."],
    steps: ["Open `/quotas?namespace=default&name=agent-a` while signed in."],
    expectedResult:
      "The page loads the selected agent immediately without manual form input.",
    edgeCondition: "Validates the deep-link lookup path for quota inspection.",
  }),
  mockScenario({
    id: "quotas-load-missing",
    title: "shows the hosted error when a selected agent has no quota view",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "error-state"],
    route: "/quotas",
    template: "quota-load-missing",
    preconditions: [
      "The quota lookup route returns 404 for the selected agent.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load a namespace/name pair that has no quota view.",
    ],
    expectedResult: "The AsyncState renders the missing-quota error.",
    edgeCondition:
      "Separates not-found behavior from generic quota API failures.",
  }),
  mockScenario({
    id: "quotas-load-error",
    title: "shows the hosted error when quota lookup fails unexpectedly",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "error-state"],
    route: "/quotas",
    template: "quota-load-error",
    preconditions: ["The quota lookup route returns a server error."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load a agent while the hosted quota route fails.",
    ],
    expectedResult: "The quota AsyncState shows the hosted error text.",
    edgeCondition: "Covers transient owner-route outages for quota lookup.",
  }),
  mockScenario({
    id: "quotas-save-success",
    title: "saves an updated quota budget successfully",
    domain: "quotas",
    tier: "tier-2-regression",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-save-success",
    preconditions: [
      "A quota view exists and the user can edit the budget form.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a` and save updated budget fields.",
    ],
    expectedResult:
      "The success message references the updated agent revision.",
    edgeCondition:
      "Covers the owner quota mutation route plus revision-backed response rendering.",
  }),
  mockScenario({
    id: "quotas-save-clear",
    title: "clears a stored budget when every field is blank",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-save-clear",
    preconditions: ["A quota view exists with an existing budget."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, blank every budget field, and save.",
    ],
    expectedResult: "The quota form saves a null budget and reports success.",
    edgeCondition:
      "Matches the product convention that an all-blank draft clears stored budget state.",
  }),
  mockScenario({
    id: "quotas-client-validation",
    title: "shows client validation when max tokens per hour is invalid",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "validation"],
    route: "/quotas",
    template: "quota-client-validation",
    preconditions: [
      "A quota view exists and the user can edit the budget form.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, enter an invalid max-tokens value, and save.",
    ],
    expectedResult: "The quota form shows the local numeric validation error.",
    edgeCondition:
      "Catches numeric draft issues before the hosted route is called.",
  }),
  mockScenario({
    id: "quotas-server-validation",
    title: "shows hosted validation details when quota update is rejected",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "validation"],
    route: "/quotas",
    template: "quota-server-validation",
    preconditions: [
      "The hosted quota mutation route rejects the submitted budget.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, submit updated budget fields, and let the route return validation errors.",
    ],
    expectedResult:
      "The quota form shows the hosted validation message and field details.",
    edgeCondition:
      "Verifies structured validation payloads render as readable feedback.",
  }),
  mockScenario({
    id: "quotas-runtime-absent",
    title:
      "renders placeholder runtime values when no quota snapshot is recorded yet",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "empty-state", "runtime"],
    route: "/quotas",
    template: "quota-runtime-absent",
    preconditions: [
      "The desired quota exists, but the runtime snapshot is null.",
    ],
    steps: ["Open `/quotas` while signed in.", "Load the selected agent."],
    expectedResult:
      "Runtime metrics display `Not recorded`-style placeholder values.",
    edgeCondition:
      "Separates desired quota state from runtime-read-model availability.",
  }),
  mockScenario({
    id: "quotas-runtime-warning",
    title: "renders warning runtime status and enforcement reason",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "runtime", "state"],
    route: "/quotas",
    template: "quota-runtime-warning",
    preconditions: [
      "The quota snapshot reports a non-healthy runtime status and enforcement reason.",
    ],
    steps: ["Open `/quotas` while signed in.", "Load the selected agent."],
    expectedResult:
      "The runtime summary shows the reported status and enforcement reason.",
    edgeCondition:
      "Keeps runtime throttling or pause decisions visible to owners.",
  }),
  mockScenario({
    id: "quotas-mobile-layout",
    title: "keeps the quota picker and editor usable on mobile",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "mobile"],
    route: "/quotas",
    viewport: "mobile",
    template: "quota-mobile",
    preconditions: ["A quota view exists for the selected agent."],
    steps: [
      "Open `/quotas` on a mobile viewport while signed in.",
      "Load the selected agent.",
    ],
    expectedResult:
      "The quota picker, summary, and editor remain usable at mobile width.",
    edgeCondition:
      "Protects a dense control-heavy page from mobile layout regressions.",
  }),
  mockScenario({
    id: "quotas-budget-action-pause",
    title: "saves quota budget with pause action selected",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "budget-action"],
    route: "/quotas",
    template: "quota-budget-action-pause",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, select 'pause' for budget action, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition:
      "Exercises the pause budget action variant through the save flow.",
  }),
  mockScenario({
    id: "quotas-budget-action-throttle",
    title: "saves quota budget with throttle action selected",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "budget-action"],
    route: "/quotas",
    template: "quota-budget-action-throttle",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, select 'throttle' for budget action, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition:
      "Exercises the throttle budget action variant through the save flow.",
  }),
  mockScenario({
    id: "quotas-budget-action-unset",
    title: "saves quota budget with budget action unset",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "budget-action"],
    route: "/quotas",
    template: "quota-budget-action-unset",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, select the empty option for budget action, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition:
      "Exercises clearing the budget action through the save flow.",
  }),
  mockScenario({
    id: "quotas-max-tokens-zero",
    title: "accepts zero as a valid max tokens per hour value",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "validation"],
    route: "/quotas",
    template: "quota-max-tokens-zero",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set max tokens to 0, and submit via form dispatch.",
    ],
    expectedResult: "No validation error appears; 0 is a valid whole number.",
    edgeCondition: "Boundary test: zero is valid unlike negative numbers.",
  }),
  mockScenario({
    id: "quotas-max-tokens-large",
    title: "saves quota budget with a very large max tokens value",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-max-tokens-large",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set max tokens to 999999, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition:
      "Exercises a large but valid token limit through the save flow.",
  }),
  mockScenario({
    id: "quotas-max-tokens-decimal",
    title: "rejects a decimal max tokens per hour value with validation error",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "validation"],
    route: "/quotas",
    template: "quota-max-tokens-decimal",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set max tokens to 100.5, and submit via form dispatch.",
    ],
    expectedResult:
      "The quota form shows a validation error about whole numbers.",
    edgeCondition: "Catches fractional input in the token limit field.",
  }),
  mockScenario({
    id: "quotas-cost-zero",
    title: "accepts zero as a valid max cost per day value",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-cost-zero",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set max cost to $0.00, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition: "Boundary test: zero cost is a valid budget configuration.",
  }),
  mockScenario({
    id: "quotas-cost-small-precision",
    title: "accepts a small precision max cost per day value",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-cost-small-precision",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set max cost to $0.01, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition: "Exercises the minimum non-zero cost precision.",
  }),
  mockScenario({
    id: "quotas-allowed-models-single",
    title: "saves quota budget with a single allowed model",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-allowed-models-single",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set allowed models to a single model, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition: "Exercises the single-model allowed list case.",
  }),
  mockScenario({
    id: "quotas-allowed-models-many",
    title: "saves quota budget with many allowed models",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-allowed-models-many",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, set allowed models to 10 comma-separated names, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition:
      "Exercises a large allowed-models list through the save flow.",
  }),
  mockScenario({
    id: "quotas-switch-agent",
    title: "switches from one agent to another and loads the new data",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "load"],
    route: "/quotas",
    template: "quota-switch-agent",
    preconditions: [
      "Quota views exist for both `default/agent-a` and `default/agent-b`.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, then change agent name to `agent-b` and load again.",
    ],
    expectedResult: "The page shows the quota state for agent-b.",
    edgeCondition: "Exercises agent switching without a full page reload.",
  }),
  mockScenario({
    id: "quotas-null-budget",
    title: "renders empty budget form fields when stored budget is null",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "empty-state"],
    route: "/quotas",
    template: "quota-null-budget",
    preconditions: ["A quota view exists with budget set to null."],
    steps: ["Open `/quotas` while signed in.", "Load the selected agent."],
    expectedResult:
      "The budget form shows empty or default values for all fields.",
    edgeCondition:
      "Separates null budget from a populated budget with zero values.",
  }),
  mockScenario({
    id: "quotas-runtime-paused",
    title: "renders paused runtime status and enforcement reason",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "runtime", "state"],
    route: "/quotas",
    template: "quota-runtime-paused",
    preconditions: [
      "The quota snapshot reports a paused runtime status with enforcement reason.",
    ],
    steps: ["Open `/quotas` while signed in.", "Load the selected agent."],
    expectedResult:
      "The runtime summary shows the paused status and enforcement reason.",
    edgeCondition:
      "Verifies the paused enforcement state is visible to owners.",
  }),
  mockScenario({
    id: "quotas-runtime-healthy",
    title: "renders healthy runtime status with default fixture",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "runtime", "state"],
    route: "/quotas",
    template: "quota-runtime-healthy",
    preconditions: ["The quota snapshot reports a healthy runtime status."],
    steps: ["Open `/quotas` while signed in.", "Load the selected agent."],
    expectedResult: "The runtime summary shows the healthy status heading.",
    edgeCondition: "Confirms the default healthy runtime renders correctly.",
  }),
  mockScenario({
    id: "quotas-picker-empty-namespace",
    title: "handles load attempt with empty namespace field",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "picker", "validation"],
    route: "/quotas",
    template: "quota-picker-empty-namespace",
    preconditions: ["The user has not filled the namespace field."],
    steps: [
      "Open `/quotas` while signed in.",
      "Leave namespace empty, fill agent name, and click Load.",
    ],
    expectedResult:
      "The picker does not crash; shows empty state or validation.",
    edgeCondition:
      "Guards against partial picker input with missing namespace.",
  }),
  mockScenario({
    id: "quotas-picker-empty-agent",
    title: "handles load attempt with empty agent name field",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "picker", "validation"],
    route: "/quotas",
    template: "quota-picker-empty-agent",
    preconditions: ["The user has not filled the agent name field."],
    steps: [
      "Open `/quotas` while signed in.",
      "Fill namespace, leave agent name empty, and click Load.",
    ],
    expectedResult:
      "The picker does not crash; shows empty state or validation.",
    edgeCondition:
      "Guards against partial picker input with missing agent name.",
  }),
  mockScenario({
    id: "quotas-picker-both-empty",
    title: "handles load attempt with both picker fields empty",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "picker", "validation"],
    route: "/quotas",
    template: "quota-picker-both-empty",
    preconditions: ["The user has not filled either picker field."],
    steps: [
      "Open `/quotas` while signed in.",
      "Leave both fields empty and click Load.",
    ],
    expectedResult: "The empty state persists or picker validation appears.",
    edgeCondition: "Guards against submitting the picker with no input at all.",
  }),
  mockScenario({
    id: "quotas-deep-link-missing-agent",
    title: "shows missing quota error when deep-linked agent does not exist",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "query-param", "error-state"],
    route: "/quotas?namespace=default&name=nonexistent",
    template: "quota-deep-link-missing-agent",
    preconditions: ["No quota view exists for the deep-linked agent."],
    steps: [
      "Open `/quotas?namespace=default&name=nonexistent` while signed in.",
    ],
    expectedResult:
      "The page shows the missing-quota error for the nonexistent agent.",
    edgeCondition: "Validates deep-link error handling for missing agents.",
  }),
  mockScenario({
    id: "quotas-save-one-field",
    title: "saves quota budget when only one field is changed",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas",
    template: "quota-save-one-field",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, change only max tokens per hour, and save.",
    ],
    expectedResult: "The success message confirms the budget was saved.",
    edgeCondition: "Exercises partial edits to the budget form.",
  }),
  mockScenario({
    id: "quotas-network-abort-load",
    title: "shows error state when quota load is aborted by network failure",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "error-state", "network"],
    route: "/quotas",
    template: "quota-network-abort-load",
    preconditions: ["The GET quota route aborts with a connection failure."],
    steps: [
      "Open `/quotas` while signed in.",
      "Attempt to load a agent while the route aborts.",
    ],
    expectedResult: "The page shows a network error state.",
    edgeCondition:
      "Covers connection-level failures distinct from HTTP errors.",
  }),
  mockScenario({
    id: "quotas-network-abort-save",
    title: "shows error feedback when quota save is aborted by network failure",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "error-state", "network"],
    route: "/quotas",
    template: "quota-network-abort-save",
    preconditions: ["The PUT quota route aborts with a connection failure."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load a agent, fill budget fields, and save while the route aborts.",
    ],
    expectedResult: "The feedback area shows a network error message.",
    edgeCondition:
      "Covers save-path connection failures distinct from validation errors.",
  }),
  mockScenario({
    id: "quotas-form-labels-accessible",
    title: "exposes accessible labels on all budget form fields",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "accessibility"],
    route: "/quotas",
    template: "quota-form-labels-accessible",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: ["Open `/quotas` while signed in.", "Load `default/agent-a`."],
    expectedResult:
      "All budget form fields are findable by their accessible labels.",
    edgeCondition:
      "Guards against label association regressions in the budget form.",
  }),
  mockScenario({
    id: "quotas-budget-action-alert",
    title: "saves quota budget with alert action selected explicitly",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "budget-action"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-budget-action-alert",
    preconditions: [
      "A quota view exists for `default/agent-a` with budget action unset.",
    ],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Select 'alert' for budget action and save.",
    ],
    expectedResult:
      "The saved budget keeps the explicit alert action selected.",
    edgeCondition:
      "Closes the only remaining explicit budget-action variant in the mocked quota matrix.",
  }),
  mockScenario({
    id: "quotas-cost-hundred",
    title: "saves quota budget with max cost per day set to 100",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-cost-hundred",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Set max cost per day to `100` and save.",
    ],
    expectedResult: "The budget saves and re-renders the `100` cost value.",
    edgeCondition:
      "Exercises the plain whole-dollar cost string variant still missing from Phase 1.",
  }),
  mockScenario({
    id: "quotas-cost-hundred-point-fifty",
    title: "saves quota budget with max cost per day set to 100.50",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-cost-hundred-point-fifty",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Set max cost per day to `100.50` and save.",
    ],
    expectedResult: "The budget saves and re-renders the `100.50` cost value.",
    edgeCondition:
      "Exercises the two-decimal max-cost variant still missing from Phase 1.",
  }),
  mockScenario({
    id: "quotas-cost-thousandth",
    title: "saves quota budget with max cost per day set to 0.001",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-cost-thousandth",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Set max cost per day to `0.001` and save.",
    ],
    expectedResult: "The budget saves and re-renders the `0.001` cost value.",
    edgeCondition:
      "Exercises the mill precision max-cost variant still missing from Phase 1.",
  }),
  mockScenario({
    id: "quotas-allowed-models-whitespace",
    title: "trims whitespace-only allowed models input to an empty saved list",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "validation"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-allowed-models-whitespace",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Replace allowed models with whitespace-only comma-separated input and save.",
    ],
    expectedResult:
      "The budget saves successfully and the allowed models field resets to empty.",
    edgeCondition:
      "Verifies the editor trims empty model entries instead of persisting whitespace.",
  }),
  mockScenario({
    id: "quotas-runtime-exceeded-none",
    title:
      "renders exceeded runtime status even when enforcement action remains none",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "runtime", "state"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-runtime-exceeded-none",
    preconditions: [
      "The quota snapshot reports budget status `exceeded` while enforcement action remains `none`.",
    ],
    steps: ["Open `/quotas?namespace=default&name=agent-a` while signed in."],
    expectedResult:
      "The runtime summary shows the exceeded heading and `Enforcement none.` text.",
    edgeCondition:
      "Covers the final planned runtime status/action pairing still missing from the mocked matrix.",
  }),
  mockScenario({
    id: "quotas-reload-after-save",
    title: "keeps saved quota edits after reloading the deep-linked quota page",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "query-param"],
    route: "/quotas?namespace=default&name=agent-a",
    template: "quota-reload-after-save",
    preconditions: [
      "A quota view exists for `default/agent-a` and can be loaded via query parameters.",
    ],
    steps: [
      "Open `/quotas?namespace=default&name=agent-a` while signed in.",
      "Save updated budget values and reload the page.",
    ],
    expectedResult:
      "The reloaded form shows the saved budget values for the same agent.",
    edgeCondition:
      "Exercises the persisted mocked state through a post-save page reload.",
  }),
  mockScenario({
    id: "quotas-switch-agent-reset",
    title:
      "resets unsaved budget draft fields when switching from agent A to agent B",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "load", "edit"],
    route: "/quotas",
    template: "quota-switch-agent-reset",
    preconditions: [
      "Quota views exist for both `default/agent-a` and `default/agent-b` with different budgets.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, make unsaved form edits, then load `default/agent-b`.",
    ],
    expectedResult:
      "The budget form resets to agent-b's stored values instead of keeping agent-a draft edits.",
    edgeCondition:
      "Covers reset behavior when the selected Agent changes without saving first.",
  }),
  mockScenario({
    id: "quotas-save-loading-state",
    title:
      "disables the budget form and shows saving state while a quota save is pending",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "edit", "loading"],
    route: "/quotas",
    template: "quota-save-loading-state",
    preconditions: [
      "A quota save request can be held in flight by the mock route.",
    ],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, submit a budget change, and observe the form before the response resolves.",
    ],
    expectedResult:
      "The save button changes to `Saving...` and the form fields are disabled until the request completes.",
    edgeCondition:
      "Protects the pending mutation experience without needing app changes outside the mock executor.",
  }),
  mockScenario({
    id: "quotas-feedback-live-region",
    title: "announces quota save feedback through the polite live region",
    domain: "quotas",
    tier: "tier-3-matrix",
    tags: ["quotas", "accessibility", "edit"],
    route: "/quotas",
    template: "quota-feedback-live-region",
    preconditions: ["A quota view exists for `default/agent-a`."],
    steps: [
      "Open `/quotas` while signed in.",
      "Load `default/agent-a`, save an updated budget, and inspect the feedback region.",
    ],
    expectedResult:
      "The success feedback renders inside the `aria-live=polite` quota feedback container.",
    edgeCondition:
      "Adds an accessibility check beyond field labels without requiring app changes outside the mock suite.",
  }),
  catalogOnlyScenario({
    id: "quotas-query-parameter-whitespace",
    title: "trims whitespace in query-parameter agent identity before lookup",
    domain: "quotas",
    tags: ["quotas", "query-param", "catalog-only"],
    route: "/quotas?namespace=%20default%20&name=%20agent-a%20",
    template: "catalog-only",
    preconditions: ["The user opens a whitespace-padded quota deep link."],
    steps: ["Open the deep link while signed in."],
    expectedResult:
      "The page should normalize the agent identity before lookup.",
    edgeCondition:
      "Catalog-only until query-param trimming is explicitly specified as a product contract.",
  }),
  catalogOnlyScenario({
    id: "quotas-budget-history-audit-trail",
    title: "documents budget change audit events for compliance tracking",
    domain: "quotas",
    tags: ["quotas", "audit", "catalog-only"],
    route: "/quotas",
    template: "catalog-only",
    preconditions: ["Budget changes have been made to a agent."],
    steps: ["Review budget change audit trail for a agent."],
    expectedResult:
      "Audit events are recorded for each budget change with timestamps and actor.",
    edgeCondition:
      "Catalog-only until budget audit trail is implemented as a product feature.",
  }),
  catalogOnlyScenario({
    id: "quotas-multi-agent-comparison",
    title: "documents comparing quota configurations across multiple agents",
    domain: "quotas",
    tags: ["quotas", "comparison", "catalog-only"],
    route: "/quotas",
    template: "catalog-only",
    preconditions: [
      "Multiple agents exist with different quota configurations.",
    ],
    steps: ["Compare quota settings across agents side by side."],
    expectedResult:
      "A comparison view shows differences in budget and runtime across agents.",
    edgeCondition:
      "Catalog-only until multi-agent comparison is implemented as a product feature.",
  }),
];
