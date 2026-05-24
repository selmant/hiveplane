import {
  mockScenario,
  catalogOnlyScenario,
  viewportLabel,
  resourceKinds,
  resourceId,
  resourceName,
} from "./shared.mjs";

function createResourceScenarios(kind) {
  const name = resourceName(kind);
  const kindSlug = kind.kind.toLowerCase();
  return [
    ...["desktop", "mobile"].map((viewport) =>
      mockScenario({
        id: resourceId(kind, `list-${viewport}`),
        title: `shows the ${kind.label} collection on ${viewportLabel(viewport)}`,
        domain: "resources",
        kind: kind.kind,
        tier: "tier-2-regression",
        tags: ["resources", "list", kindSlug, viewport],
        route: kind.collectionRoute,
        viewport,
        template: "resource-list",
        params: { kind: kind.kind },
        preconditions: [
          `The workspace already contains at least one ${kind.singular}.`,
        ],
        steps: [
          "Open `/resources` while signed in.",
          `Select the ${kind.label} card.`,
        ],
        expectedResult:
          "The table, summary cards, and selected-resource detail panel render the chosen kind.",
        edgeCondition:
          "Ensures the multi-kind index remains readable on both desktop and mobile layouts.",
      }),
    ),
    mockScenario({
      id: resourceId(kind, "empty"),
      title: `shows the empty state when no ${kind.label.toLowerCase()} exist`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "empty-state", kindSlug],
      route: kind.collectionRoute,
      template: "resource-empty",
      params: { kind: kind.kind },
      preconditions: [`The selected ${kind.label} collection has zero items.`],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card.`,
      ],
      expectedResult:
        "The list area renders the no-resources empty-state copy for the kind.",
      edgeCondition:
        "Documents per-kind zero-row behavior rather than only the default seeded happy path.",
    }),
    mockScenario({
      id: resourceId(kind, "error"),
      title: `shows the hosted error when the ${kind.singular} collection fails to load`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "error-state", kindSlug],
      route: kind.collectionRoute,
      template: "resource-error",
      params: { kind: kind.kind },
      preconditions: [
        `The selected ${kind.label} query returns a hosted error.`,
      ],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card.`,
      ],
      expectedResult:
        "The resources AsyncState shows the hosted error for the chosen kind.",
      edgeCondition:
        "Covers per-kind collection outages without relying on a single default list failure.",
    }),
    mockScenario({
      id: resourceId(kind, "failed-sync"),
      title: `surfaces sync failure details for a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "error-state", "sync-state", kindSlug],
      route: kind.collectionRoute,
      template: "resource-failed-sync",
      params: { kind: kind.kind },
      preconditions: [
        `A stored ${kind.singular} has \`sync_state=failed\` and a sync error string.`,
      ],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card and inspect the selected row.`,
      ],
      expectedResult:
        "The selected resource detail card shows a failed status and the sync error.",
      edgeCondition:
        "Confirms the index surface exposes operator-applied failure state rather than only pending/applied.",
    }),
    mockScenario({
      id: resourceId(kind, "deleted"),
      title: `shows deleted state for a soft-deleted ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "state", kindSlug],
      route: kind.collectionRoute,
      template: "resource-deleted",
      params: { kind: kind.kind },
      preconditions: [
        `A stored ${kind.singular} has a \`deleted_at\` timestamp.`,
      ],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card and inspect the selected row.`,
      ],
      expectedResult:
        "The selected resource detail card renders the deleted state and timestamp-derived badge.",
      edgeCondition:
        "Covers retained deleted rows in the desired-resource store.",
    }),
    mockScenario({
      id: resourceId(kind, "edit-load"),
      title: `loads the ${kind.singular} editor from query parameters`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "query-param", kindSlug],
      route: kind.editRoute,
      template: "resource-edit-load",
      params: { kind: kind.kind, name },
      preconditions: [
        `The requested ${kind.singular} exists in the hosted desired-resource store.`,
      ],
      steps: [`Open \`${kind.editRoute}\` while signed in.`],
      expectedResult:
        "The resource editor loads the stored resource and displays the edit heading.",
      edgeCondition:
        "Confirms deep-link edit routes remain stable for all five managed kinds.",
    }),
    mockScenario({
      id: resourceId(kind, "edit-missing"),
      title: `shows an error when the deep-linked ${kind.singular} editor target is missing`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "error-state", "query-param", kindSlug],
      route: kind.editRoute,
      template: "resource-edit-missing",
      params: { kind: kind.kind },
      preconditions: [`The deep-linked ${kind.singular} does not exist.`],
      steps: [`Open \`${kind.editRoute}\` while signed in.`],
      expectedResult:
        "The editor view shows the hosted missing-resource error state.",
      edgeCondition:
        "Protects bookmarked edit routes from silently rendering an empty form for missing resources.",
    }),
    mockScenario({
      id: resourceId(kind, "preview-saved"),
      title: `renders saved-manifest preview for ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "manifest", kindSlug],
      route: kind.manifestRoute,
      template: "resource-preview-saved",
      params: { kind: kind.kind, name },
      preconditions: [
        `The selected ${kind.singular} exists and can be rendered through the manifest route.`,
      ],
      steps: [`Open \`${kind.manifestRoute}\` while signed in.`],
      expectedResult:
        "The manifest preview page renders YAML for the saved resource and exposes download controls.",
      edgeCondition:
        "Exercises the saved-resource manifest path independently from draft preview flow.",
    }),
    mockScenario({
      id: resourceId(kind, "preview-draft"),
      title: `previews a draft ${kind.singular} manifest from the editor`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "manifest", "draft", kindSlug],
      route: kind.createRoute,
      template: "resource-preview-draft",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form can be filled with valid draft input.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the required fields and click `Preview manifest`.",
      ],
      expectedResult:
        "The browser navigates to the manifest preview route and shows draft-sourced YAML for the resource.",
      edgeCondition:
        "Validates sessionStorage-backed draft preview state for each managed kind.",
    }),
    mockScenario({
      id: resourceId(kind, "create-success"),
      title: `creates a new ${kind.singular} through the hosted desired-resource route`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "create", kindSlug],
      route: kind.createRoute,
      template: "resource-create-success",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form is filled with valid input.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the create form and submit it.",
      ],
      expectedResult:
        "The editor shows the success message and navigates into the edit route for the created resource.",
      edgeCondition:
        "Covers owner-authored desired-state creation across all five resource kinds.",
    }),
    mockScenario({
      id: resourceId(kind, "create-validation"),
      title: `shows hosted validation details when ${kind.singular} creation fails`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "validation", kindSlug],
      route: kind.createRoute,
      template: "resource-create-validation",
      params: { kind: kind.kind },
      preconditions: [
        `The hosted create route rejects the ${kind.singular} payload with validation details.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form and submit it.",
      ],
      expectedResult:
        "The form renders the hosted validation message and detailed field-level errors.",
      edgeCondition:
        "Ensures server-side validation feedback is surfaced instead of collapsed to a generic failure.",
    }),
    mockScenario({
      id: resourceId(kind, "edit-save"),
      title: `saves edits to an existing ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "edit", kindSlug],
      route: kind.editRoute,
      template: "resource-edit-save",
      params: { kind: kind.kind, name },
      preconditions: [
        `The target ${kind.singular} exists and the edit form has valid mutable fields.`,
      ],
      steps: [
        `Open \`${kind.editRoute}\` while signed in.`,
        "Change one field and save.",
      ],
      expectedResult:
        "The editor shows the save success message without leaving the edit route.",
      edgeCondition:
        "Confirms update mutations preserve deep-link identity while refreshing editor state.",
    }),
    mockScenario({
      id: resourceId(kind, "identity-validation"),
      title: `blocks ${kind.singular} create when namespace or name is missing`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "validation", kindSlug],
      route: kind.createRoute,
      template: "resource-local-identity-validation",
      params: { kind: kind.kind },
      preconditions: [`The ${kind.singular} create form is open.`],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Submit without namespace and name.",
      ],
      expectedResult:
        "The editor shows the local identity validation error before any API request is used.",
      edgeCondition:
        "Covers the shared identity guard across all resource editor variants.",
    }),
    mockScenario({
      id: resourceId(kind, "deep-link-create"),
      title: `renders the ${kind.singular} create route directly from query parameters`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "query-param", kindSlug],
      route: kind.createRoute,
      template: "resource-deep-link-create",
      params: { kind: kind.kind },
      preconditions: [
        `The user opens the ${kind.singular} create URL directly.`,
      ],
      steps: [`Open \`${kind.createRoute}\` while signed in.`],
      expectedResult: "The editor opens in create mode for the requested kind.",
      edgeCondition:
        "Guards route parsing for explicit `kind` and `mode` query parameters.",
    }),
    catalogOnlyScenario({
      id: resourceId(kind, "delete-flow"),
      title: `marks an existing ${kind.singular} as deleted from the owner UI`,
      domain: "resources",
      kind: kind.kind,
      tags: ["resources", "delete", "catalog-only", kindSlug],
      route: kind.editRoute,
      template: "catalog-only",
      preconditions: [
        `A delete affordance exists for the selected ${kind.singular}.`,
      ],
      steps: [`Open \`${kind.editRoute}\`.`, "Trigger delete and confirm it."],
      expectedResult:
        "The selected resource should move into the deleted state.",
      edgeCondition:
        "Catalog-only because the current UI does not yet expose a delete action.",
    }),
    catalogOnlyScenario({
      id: resourceId(kind, "conflict"),
      title: `shows a conflict error when ${kind.singular} creation races with an existing resource`,
      domain: "resources",
      kind: kind.kind,
      tags: ["resources", "conflict", "catalog-only", kindSlug],
      route: kind.createRoute,
      template: "catalog-only",
      preconditions: [
        `The create route returns a conflict for the requested ${kind.singular}.`,
      ],
      steps: [`Open \`${kind.createRoute}\`.`, "Submit valid create input."],
      expectedResult:
        "The editor should surface the conflict instead of a generic failure.",
      edgeCondition:
        "Documents owner-visible conflict handling even though current mock execution focuses on validation and missing-resource cases.",
    }),
    mockScenario({
      id: resourceId(kind, "create-conflict"),
      title: `shows a 409 conflict error when creating a duplicate ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "conflict", "create", kindSlug],
      route: kind.createRoute,
      template: "resource-create-conflict",
      params: { kind: kind.kind },
      preconditions: [
        `The hosted create route returns a 409 conflict for the ${kind.singular}.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form and submit it.",
      ],
      expectedResult:
        "The editor feedback area shows the conflict error message from the server.",
      edgeCondition:
        "Exercises 409 conflict handling in the create flow for each resource kind.",
    }),
    mockScenario({
      id: resourceId(kind, "network-abort-create"),
      title: `shows a network error when ${kind.singular} creation is aborted`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "network", "create", kindSlug],
      route: kind.createRoute,
      template: "resource-network-abort-create",
      params: { kind: kind.kind },
      preconditions: [
        `The hosted create route aborts with a connection failure for the ${kind.singular}.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form and submit it.",
      ],
      expectedResult: "The editor feedback area shows a network error message.",
      edgeCondition:
        "Covers connection-level failures during resource creation for each kind.",
    }),
    mockScenario({
      id: resourceId(kind, "network-abort-save"),
      title: `shows a network error when saving edits to a ${kind.singular} is aborted`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "network", "edit", kindSlug],
      route: kind.editRoute,
      template: "resource-network-abort-save",
      params: { kind: kind.kind, name },
      preconditions: [
        `The hosted update route aborts with a connection failure for the ${kind.singular}.`,
      ],
      steps: [
        `Open \`${kind.editRoute}\` while signed in.`,
        "Mutate a field and submit.",
      ],
      expectedResult: "The editor feedback area shows a network error message.",
      edgeCondition:
        "Covers connection-level failures during resource update for each kind.",
    }),
    mockScenario({
      id: resourceId(kind, "pending-sync"),
      title: `shows the pending sync state pill for a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "sync-state", kindSlug],
      route: kind.collectionRoute,
      template: "resource-pending-sync",
      params: { kind: kind.kind },
      preconditions: [
        `A stored ${kind.singular} has \`sync_state=pending\` and no \`last_synced_at\`.`,
      ],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card and inspect the selected row.`,
      ],
      expectedResult:
        "The selected resource detail card shows a Pending state pill.",
      edgeCondition:
        "Confirms the index surface exposes pending sync state rather than only applied/failed.",
    }),
    mockScenario({
      id: resourceId(kind, "multiple-list"),
      title: `shows multiple ${kind.label.toLowerCase()} in the resource list`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "list", kindSlug],
      route: kind.collectionRoute,
      template: "resource-multiple-list",
      params: { kind: kind.kind },
      preconditions: [
        `The workspace contains at least three ${kind.label.toLowerCase()}.`,
      ],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card.`,
      ],
      expectedResult: "The resource list shows at least two resource names.",
      edgeCondition:
        "Validates multi-row rendering in the resource list for each kind.",
    }),
    mockScenario({
      id: resourceId(kind, "edit-readonly-identity"),
      title: `disables namespace and name fields when editing a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "edit", "readonly", kindSlug],
      route: kind.editRoute,
      template: "resource-edit-readonly-identity",
      params: { kind: kind.kind, name },
      preconditions: [
        `The target ${kind.singular} exists and the edit form is loaded.`,
      ],
      steps: [`Open \`${kind.editRoute}\` while signed in.`],
      expectedResult:
        "The Namespace and Name fields are disabled in the edit form.",
      edgeCondition:
        "Confirms identity fields are locked in edit mode for all resource kinds.",
    }),
    mockScenario({
      id: resourceId(kind, "double-submit"),
      title: `handles rapid double-submit when creating a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "create", "double-submit", kindSlug],
      route: kind.createRoute,
      template: "resource-double-submit",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form is filled with valid input.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form and click submit twice rapidly.",
      ],
      expectedResult:
        "The editor shows the success message without duplicate submissions.",
      edgeCondition:
        "Guards against accidental double-submit creating duplicate resources.",
    }),
    mockScenario({
      id: resourceId(kind, "create-minimum"),
      title: `creates a ${kind.singular} with the minimum supported fields`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "create", "minimum-fields", kindSlug],
      route: kind.createRoute,
      template: "resource-create-minimum",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create route accepts a sparse but valid payload.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill only the identity fields and the minimum kind-specific controls, then submit.",
      ],
      expectedResult:
        "The create flow succeeds and opens the new resource in edit mode without requiring optional fields.",
      edgeCondition:
        "Covers the lowest-friction authoring path so optional controls can stay blank for every managed kind.",
    }),
    mockScenario({
      id: resourceId(kind, "create-all-optionals"),
      title: `creates a richly configured ${kind.singular} with optional fields populated`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "create", "all-optionals", kindSlug],
      route: kind.createRoute,
      template: "resource-create-all-optionals",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form supports a fully populated draft payload.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the create form with a dense payload including optional fields where supported, then submit.",
      ],
      expectedResult:
        "The create flow succeeds and the edit view reflects the richer payload.",
      edgeCondition:
        "Extends coverage beyond the default happy path by exercising the broadest per-kind draft shape the editor can produce.",
    }),
    mockScenario({
      id: resourceId(kind, "create-long-name"),
      title: `creates a ${kind.singular} with a 63-character resource name`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "create", "identity", kindSlug],
      route: kind.createRoute,
      template: "resource-create-long-name",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form is filled with valid input and a long DNS-style name.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form with a valid 63-character resource name and submit.",
      ],
      expectedResult:
        "The long resource name is preserved through creation and the edit route identity.",
      edgeCondition:
        "Covers the practical upper bound used by Kubernetes-style resource names.",
    }),
    mockScenario({
      id: resourceId(kind, "create-hyphenated-namespace"),
      title: `creates a ${kind.singular} inside a hyphenated namespace`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "create", "identity", kindSlug],
      route: kind.createRoute,
      template: "resource-create-hyphenated-namespace",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} create form is filled with valid input and a hyphenated namespace.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form with a namespace containing hyphens and submit.",
      ],
      expectedResult:
        "The created resource preserves the namespace across the success message and edit route.",
      edgeCondition:
        "Guards namespace identity handling without relying only on the default `default` fixture.",
    }),
    mockScenario({
      id: resourceId(kind, "preview-complex-draft"),
      title: `previews a complex draft manifest for ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-2-regression",
      tags: ["resources", "manifest", "draft", "complex", kindSlug],
      route: kind.createRoute,
      template: "resource-preview-complex-draft",
      params: { kind: kind.kind },
      preconditions: [
        `The ${kind.singular} draft editor can produce a complex nested payload.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill a complex draft and click `Preview manifest`.",
      ],
      expectedResult:
        "The manifest preview loads and reflects the complex draft payload rather than only the sparse happy path.",
      edgeCondition:
        "Exercises richer nested specs through the draft-preview sessionStorage route for every managed kind.",
    }),
    mockScenario({
      id: resourceId(kind, "collection-count-badge"),
      title: `keeps ${kind.label.toLowerCase()} collection counts in sync across summary surfaces`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "list", "count", kindSlug],
      route: kind.collectionRoute,
      template: "resource-collection-count-badge",
      params: { kind: kind.kind },
      preconditions: [`The ${kind.label} collection contains four rows.`],
      steps: [
        "Open `/resources` while signed in.",
        `Select the ${kind.label} card.`,
      ],
      expectedResult:
        "The kind card count, visible-rows summary card, and table heading all report the same row count.",
      edgeCondition:
        "Protects summary-card accuracy when the selected collection grows beyond the single seeded default row.",
    }),
    mockScenario({
      id: resourceId(kind, "create-loading-state"),
      title: `shows a loading submit state while creating a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "create", "loading-state", kindSlug],
      route: kind.createRoute,
      template: "resource-create-loading-state",
      params: { kind: kind.kind },
      preconditions: [
        `The hosted ${kind.singular} create route resolves slowly after a valid submit.`,
      ],
      steps: [
        `Open \`${kind.createRoute}\` while signed in.`,
        "Fill the form, submit once, and observe the pending state before the response resolves.",
      ],
      expectedResult:
        "The primary action switches to a loading state, form controls disable, and success appears after the response resolves.",
      edgeCondition:
        "Covers the shared resource-editor submit state instead of only instant-success mocks.",
    }),
    mockScenario({
      id: resourceId(kind, "save-loading-state"),
      title: `shows a loading submit state while saving a ${kind.singular}`,
      domain: "resources",
      kind: kind.kind,
      tier: "tier-3-matrix",
      tags: ["resources", "edit", "loading-state", kindSlug],
      route: kind.editRoute,
      template: "resource-save-loading-state",
      params: { kind: kind.kind, name },
      preconditions: [
        `The hosted ${kind.singular} save route resolves slowly after a valid edit.`,
      ],
      steps: [
        `Open \`${kind.editRoute}\` while signed in.`,
        "Mutate a field, submit once, and observe the pending state before the response resolves.",
      ],
      expectedResult:
        "The save button shows the loading state, mutable controls disable, and the success message appears after the response resolves.",
      edgeCondition:
        "Exercises the shared edit-form pending state independently from the existing double-submit coverage.",
    }),
  ];
}

export const resourceScenarios = [
  ...resourceKinds.flatMap(createResourceScenarios),
  mockScenario({
    id: "resources-kind-switch-resets-editor",
    title: "resets editor state when switching between resource kinds",
    domain: "resources",
    tier: "tier-3-matrix",
    tags: ["resources", "kind-switch", "editor"],
    route: "/resources",
    template: "resources-kind-switch-resets-editor",
    params: {},
    preconditions: ["The workspace contains at least one Agent and one Agent."],
    steps: [
      "Open `/resources` while signed in.",
      "Select the Agents card.",
      "Switch to the Agents card.",
    ],
    expectedResult:
      "The editor state updates to reflect the newly selected kind.",
    edgeCondition:
      "Confirms kind switching clears stale editor state from the previous kind.",
  }),
  mockScenario({
    id: "resources-index-default-kind",
    title: "selects the first resource kind by default on the index route",
    domain: "resources",
    tier: "tier-3-matrix",
    tags: ["resources", "default-kind", "index"],
    route: "/resources",
    template: "resources-index-default-kind",
    params: {},
    preconditions: ["The workspace contains at least one Agent."],
    steps: ["Open `/resources` while signed in."],
    expectedResult: "The Agents kind is selected by default.",
    edgeCondition:
      "Guards the default kind selection on the resources index route.",
  }),
];
