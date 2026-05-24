import { mockScenario, catalogOnlyScenario } from "./shared.mjs";

export const bootstrapScenarios = [
  mockScenario({
    id: "bootstrap-defaults-from-company",
    title:
      "derives default bootstrap settings from the company slug when no cluster exists",
    domain: "bootstrap",
    tier: "tier-2-regression",
    tags: ["bootstrap", "defaults", "empty-state"],
    route: "/bootstrap",
    template: "bootstrap-defaults",
    preconditions: [
      "The company route succeeds and the cluster route returns 404.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Wait for the settings form to load.",
    ],
    expectedResult:
      "Cluster name defaults from the company slug while namespace and release use the expected defaults.",
    edgeCondition:
      "Verifies bootstrap still works before any cluster registration exists.",
  }),
  mockScenario({
    id: "bootstrap-prefilled-from-cluster",
    title: "prefills bootstrap settings from the current cluster record",
    domain: "bootstrap",
    tier: "tier-2-regression",
    tags: ["bootstrap", "defaults", "cluster"],
    route: "/bootstrap",
    template: "bootstrap-prefilled",
    preconditions: [
      "The company route and the current-cluster route both succeed.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Wait for the settings form to initialize.",
    ],
    expectedResult:
      "The form reflects the current cluster name, namespace, and Helm release.",
    edgeCondition:
      "Keeps bundle generation aligned with existing registered-cluster metadata.",
  }),
  mockScenario({
    id: "bootstrap-generate-success",
    title: "generates a bundle and exposes the archive download affordance",
    domain: "bootstrap",
    tier: "tier-2-regression",
    tags: ["bootstrap", "download"],
    route: "/bootstrap",
    template: "bootstrap-generate-success",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Edit the settings and submit the form.",
    ],
    expectedResult:
      "The bundle metadata panel becomes ready and the generated archive name is shown.",
    edgeCondition:
      "Confirms the server-rendered metadata is surfaced before any archive is downloaded.",
  }),
  ...[
    ["clusterName", "cluster name"],
    ["namespace", "namespace"],
    ["helmReleaseName", "Helm release name"],
  ].map(([field, label]) =>
    mockScenario({
      id: `bootstrap-validation-${field}`,
      title: `shows client validation when ${label} is blank`,
      domain: "bootstrap",
      tier: "tier-3-matrix",
      tags: ["bootstrap", "validation"],
      route: "/bootstrap",
      template: "bootstrap-validation",
      params: { field },
      preconditions: ["The settings form is visible."],
      steps: [
        "Open `/bootstrap` while signed in.",
        `Clear the ${label} field and submit.`,
      ],
      expectedResult:
        "The form shows the relevant client-side validation message.",
      edgeCondition:
        "Prevents avoidable bundle-generation requests with missing install inputs.",
    }),
  ),
  mockScenario({
    id: "bootstrap-generate-error",
    title: "shows the hosted error when bundle generation fails",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state"],
    route: "/bootstrap",
    template: "bootstrap-generate-error",
    preconditions: [
      "The hosted bundle generation route returns an error response.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Submit valid settings and allow the route to fail.",
    ],
    expectedResult:
      "The form shows the hosted error message in its feedback area.",
    edgeCondition:
      "Ensures bundle failures do not silently fail or leave stale success state behind.",
  }),
  mockScenario({
    id: "bootstrap-download-disabled-before-generate",
    title: "keeps archive download disabled before a bundle exists",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download", "empty-state"],
    route: "/bootstrap",
    template: "bootstrap-download-disabled",
    preconditions: [
      "No bundle has been generated in the current browser session.",
    ],
    steps: ["Open `/bootstrap` while signed in."],
    expectedResult:
      "The bundle panel stays in its waiting state and the archive button is disabled.",
    edgeCondition:
      "Prevents accidental download calls before bundle metadata exists.",
  }),
  mockScenario({
    id: "bootstrap-download-success",
    title: "downloads the generated archive after bundle metadata is ready",
    domain: "bootstrap",
    tier: "tier-2-regression",
    tags: ["bootstrap", "download"],
    route: "/bootstrap",
    template: "bootstrap-download-success",
    preconditions: ["Bundle metadata has already been generated successfully."],
    steps: ["Generate a bootstrap bundle.", "Click `Download archive`."],
    expectedResult:
      "The browser receives a download with the generated archive filename.",
    edgeCondition:
      "Validates the binary download path separately from bundle metadata generation.",
  }),
  mockScenario({
    id: "bootstrap-download-error",
    title: "surfaces download failures in the bundle panel",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download", "error-state"],
    route: "/bootstrap",
    template: "bootstrap-download-error",
    preconditions: ["Bundle metadata exists, but the download route fails."],
    steps: [
      "Generate a bootstrap bundle.",
      "Click `Download archive` while the download route returns an error.",
    ],
    expectedResult: "The bundle panel renders the download error message.",
    edgeCondition:
      "Keeps download errors distinct from bundle-generation errors.",
  }),
  mockScenario({
    id: "bootstrap-company-error",
    title:
      "renders the page-level error state when company context cannot be loaded",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state"],
    route: "/bootstrap",
    template: "bootstrap-company-error",
    preconditions: ["The company route fails before bootstrap form rendering."],
    steps: ["Open `/bootstrap` while signed in."],
    expectedResult: "The page shows the bootstrap workspace error state.",
    edgeCondition:
      "Ensures the page fails clearly before any cluster-specific logic runs.",
  }),
  mockScenario({
    id: "bootstrap-cluster-error",
    title:
      "falls back to default settings while still surfacing cluster lookup errors",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state", "cluster"],
    route: "/bootstrap",
    template: "bootstrap-cluster-error",
    preconditions: ["The company route succeeds, but the cluster route fails."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Inspect the form and support card after the cluster request fails.",
    ],
    expectedResult:
      "The form still renders default values while the cluster support card shows the error.",
    edgeCondition:
      "Matches the page implementation that defaults settings independently from support-card state.",
  }),
  mockScenario({
    id: "bootstrap-cluster-empty",
    title:
      "shows the no-cluster empty state below the form when no cluster is registered",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "empty-state", "cluster"],
    route: "/bootstrap",
    template: "bootstrap-cluster-empty",
    preconditions: [
      "The company route succeeds and the cluster route returns 404.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Inspect the supporting current-cluster card.",
    ],
    expectedResult:
      "The support card shows the explicit no-cluster empty-state copy.",
    edgeCondition:
      "Covers the pre-registration owner journey before a cluster exists.",
  }),
  mockScenario({
    id: "bootstrap-mobile-form",
    title: "keeps the bootstrap form and bundle panel usable on mobile",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "mobile"],
    route: "/bootstrap",
    viewport: "mobile",
    template: "bootstrap-mobile",
    preconditions: [
      "The owner is signed in and the bootstrap page loads successfully.",
    ],
    steps: [
      "Open `/bootstrap` on a mobile viewport.",
      "Inspect the form controls and bundle panel actions.",
    ],
    expectedResult:
      "Primary controls remain visible and actionable at mobile width.",
    edgeCondition:
      "Protects the dense two-column bootstrap layout from collapsing critical controls.",
  }),
  mockScenario({
    id: "bootstrap-long-cluster-name",
    title:
      "accepts a 63-character cluster name and reflects it in the archive name",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "validation", "edge-case"],
    route: "/bootstrap",
    template: "bootstrap-long-cluster-name",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Fill cluster name with a 63-character string and generate the bundle.",
    ],
    expectedResult:
      "The archive name contains the full 63-character cluster name.",
    edgeCondition:
      "Validates that maximum-length Kubernetes names are accepted end-to-end.",
  }),
  mockScenario({
    id: "bootstrap-special-chars-namespace",
    title: "accepts a namespace containing a dot and generates successfully",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "validation", "edge-case"],
    route: "/bootstrap",
    template: "bootstrap-special-chars-namespace",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Fill namespace with a dot-containing value and generate the bundle.",
    ],
    expectedResult:
      "The bundle generation succeeds and the success message is visible.",
    edgeCondition:
      "Ensures namespace values with dots are not rejected by client-side validation.",
  }),
  mockScenario({
    id: "bootstrap-regenerate-after-success",
    title:
      "regenerates a bundle with new settings after a prior successful generation",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download", "regression"],
    route: "/bootstrap",
    template: "bootstrap-regenerate-after-success",
    preconditions: [
      "The settings form is loaded and a bundle has already been generated.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Generate a bundle, then change the cluster name and generate again.",
    ],
    expectedResult: "The archive name updates to reflect the new cluster name.",
    edgeCondition:
      "Prevents stale bundle metadata from persisting after re-generation.",
  }),
  mockScenario({
    id: "bootstrap-form-state-after-error",
    title: "preserves form field values after a generation error",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state", "form"],
    route: "/bootstrap",
    template: "bootstrap-form-state-after-error",
    preconditions: [
      "The hosted bundle generation route returns an error response.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Fill all fields, submit, and verify form state after the error.",
    ],
    expectedResult:
      "The error is visible and all form fields retain their entered values.",
    edgeCondition:
      "Ensures form state is not cleared when the server rejects the request.",
  }),
  mockScenario({
    id: "bootstrap-generate-loading-state",
    title: "disables the generate button while the bundle request is in flight",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "loading"],
    route: "/bootstrap",
    template: "bootstrap-generate-loading-state",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Submit the form while the POST route is artificially delayed.",
    ],
    expectedResult:
      "The generate button is disabled during the in-flight request.",
    edgeCondition:
      "Prevents double-submission while the bundle request is pending.",
  }),
  mockScenario({
    id: "bootstrap-all-fields-blank",
    title: "shows validation when all three fields are blank",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "validation"],
    route: "/bootstrap",
    template: "bootstrap-all-fields-blank",
    preconditions: ["The settings form is visible."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Clear all three fields and submit.",
    ],
    expectedResult: "At least one validation message is shown.",
    edgeCondition:
      "Covers the degenerate case where the owner blanks every input.",
  }),
  ...[
    {
      id: "bootstrap-two-fields-blank",
      title:
        "shows validation for cluster name when cluster name and namespace are blank",
      clearedFields: ["clusterName", "namespace"],
      expectedResult: "The form shows validation for the cluster name field.",
      expectedMessage: "Enter a cluster name.",
      step: "Clear cluster name and namespace but keep helm release, then submit.",
    },
    {
      id: "bootstrap-two-fields-blank-cluster-and-helm-release",
      title:
        "shows validation for cluster name when cluster name and Helm release name are blank",
      clearedFields: ["clusterName", "helmReleaseName"],
      expectedResult: "The form shows validation for the cluster name field.",
      expectedMessage: "Enter a cluster name.",
      step: "Clear cluster name and Helm release name but keep namespace, then submit.",
    },
    {
      id: "bootstrap-two-fields-blank-namespace-and-helm-release",
      title:
        "shows validation for namespace when namespace and Helm release name are blank",
      clearedFields: ["namespace", "helmReleaseName"],
      expectedResult: "The form shows validation for the namespace field.",
      expectedMessage: "Enter a namespace.",
      step: "Clear namespace and Helm release name but keep cluster name, then submit.",
    },
  ].map(({ id, title, clearedFields, expectedResult, expectedMessage, step }) =>
    mockScenario({
      id,
      title,
      domain: "bootstrap",
      tier: "tier-3-matrix",
      tags: ["bootstrap", "validation"],
      route: "/bootstrap",
      template: "bootstrap-two-fields-blank",
      params: { clearedFields, expectedMessage },
      preconditions: ["The settings form is visible."],
      steps: ["Open `/bootstrap` while signed in.", step],
      expectedResult,
      edgeCondition:
        "Verifies multi-field blank submission still triggers relevant validation.",
    }),
  ),
  mockScenario({
    id: "bootstrap-network-abort-generate",
    title:
      "shows error feedback when the generate request is aborted by a network failure",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state", "network"],
    route: "/bootstrap",
    template: "bootstrap-network-abort-generate",
    preconditions: ["The POST bundle route aborts with a connection failure."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Fill valid settings and submit the form.",
    ],
    expectedResult:
      "The form surfaces error feedback from the aborted request.",
    edgeCondition: "Covers total network failure during bundle generation.",
  }),
  mockScenario({
    id: "bootstrap-network-abort-download",
    title:
      "shows error feedback when the download request is aborted by a network failure",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state", "network"],
    route: "/bootstrap",
    template: "bootstrap-network-abort-download",
    preconditions: ["Bundle metadata exists but the download route aborts."],
    steps: [
      "Generate a bootstrap bundle.",
      "Click `Download archive` while the download route aborts.",
    ],
    expectedResult:
      "The bundle panel renders error feedback from the aborted download.",
    edgeCondition: "Covers total network failure during archive download.",
  }),
  mockScenario({
    id: "bootstrap-company-error-cluster-success",
    title: "shows company error even when the cluster route succeeds",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "error-state"],
    route: "/bootstrap",
    template: "bootstrap-company-error-cluster-success",
    preconditions: ["The company route fails but the cluster route succeeds."],
    steps: ["Open `/bootstrap` while signed in."],
    expectedResult: "The page shows the company error state.",
    edgeCondition:
      "Ensures company context failure takes precedence even with a valid cluster.",
  }),
  mockScenario({
    id: "bootstrap-archive-name-display",
    title: "displays the generated archive filename after bundle generation",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download"],
    route: "/bootstrap",
    template: "bootstrap-archive-name-display",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Fill cluster name with a known value and generate the bundle.",
    ],
    expectedResult: "The archive name text is visible in the bundle panel.",
    edgeCondition:
      "Explicitly verifies the archive filename pattern matches the cluster name.",
  }),
  mockScenario({
    id: "bootstrap-download-path-display",
    title: "displays the download path after bundle generation",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download"],
    route: "/bootstrap",
    template: "bootstrap-download-path-display",
    preconditions: ["The settings form is loaded with valid values."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Generate a bundle and inspect the bundle panel.",
    ],
    expectedResult: "The download path text is visible in the bundle panel.",
    edgeCondition:
      "Verifies the download URL segment is rendered after generation.",
  }),
  mockScenario({
    id: "bootstrap-bundle-metadata-complete",
    title: "renders all hosted bundle metadata fields after generation",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download", "metadata"],
    route: "/bootstrap",
    template: "bootstrap-bundle-metadata-complete",
    preconditions: [
      "The hosted bundle route returns the full metadata payload.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Submit valid settings and inspect the bundle metadata grid.",
    ],
    expectedResult:
      "The bundle panel shows cluster ID, cluster name, namespace, Helm release, chart directory, values file, install readme, and download path.",
    edgeCondition: "Guards against partially rendered hosted bundle metadata.",
  }),
  mockScenario({
    id: "bootstrap-download-loading-state",
    title:
      "disables the download button while the archive request is in flight",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "download", "loading"],
    route: "/bootstrap",
    template: "bootstrap-download-loading-state",
    preconditions: ["Bundle metadata has already been generated successfully."],
    steps: [
      "Generate a bootstrap bundle.",
      "Click `Download archive` while the download route is artificially delayed.",
    ],
    expectedResult:
      "The download button switches to its busy label and remains disabled until the request completes.",
    edgeCondition:
      "Prevents repeated download clicks while the browser waits on the hosted archive response.",
  }),
  mockScenario({
    id: "bootstrap-prefill-missing-cluster-fields",
    title:
      "renders the form with defaults when the cluster record has missing fields",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "defaults", "edge-case"],
    route: "/bootstrap",
    template: "bootstrap-prefill-missing-cluster-fields",
    preconditions: [
      "The cluster route returns a record with null/empty field values.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Inspect the form fields after loading.",
    ],
    expectedResult:
      "The form renders with default values despite missing cluster fields.",
    edgeCondition:
      "Ensures incomplete cluster metadata does not break form initialization.",
  }),
  mockScenario({
    id: "bootstrap-settings-form-labels",
    title: "renders all expected form labels on the bootstrap page",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "form"],
    route: "/bootstrap",
    template: "bootstrap-settings-form-labels",
    preconditions: ["The bootstrap page loads successfully."],
    steps: ["Open `/bootstrap` while signed in."],
    expectedResult:
      "All three form labels are present: Cluster name, Namespace, Helm release name.",
    edgeCondition:
      "Guards against label regressions that would break accessibility selectors.",
  }),
  mockScenario({
    id: "bootstrap-page-structure",
    title:
      "renders the bootstrap page landmarks, headings, and waiting-state copy",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "accessibility", "empty-state"],
    route: "/bootstrap",
    template: "bootstrap-page-structure",
    preconditions: [
      "The bootstrap page loads successfully before any bundle generation.",
    ],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Inspect the main landmark, workspace navigation, and bootstrap headings.",
    ],
    expectedResult:
      "The page exposes its main landmark, workspace navigation, hero heading, form heading, and waiting-state bundle heading.",
    edgeCondition:
      "Protects the shell structure and waiting-state copy that keyboard and assistive-technology users rely on.",
  }),
  mockScenario({
    id: "bootstrap-bundle-panel-waiting",
    title: "shows the waiting state in the bundle panel before any generation",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "empty-state"],
    route: "/bootstrap",
    template: "bootstrap-bundle-panel-waiting",
    preconditions: [
      "No bundle has been generated in the current browser session.",
    ],
    steps: ["Open `/bootstrap` while signed in."],
    expectedResult: "The bundle panel shows its waiting state text.",
    edgeCondition:
      "Verifies the initial bundle panel copy before any generation occurs.",
  }),
  mockScenario({
    id: "bootstrap-tab-order-through-form",
    title:
      "tabs through the bootstrap form controls in order and reaches the download action",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "accessibility", "download"],
    route: "/bootstrap",
    template: "bootstrap-tab-order-through-form",
    preconditions: [
      "A bundle has already been generated so the download button is enabled.",
    ],
    steps: [
      "Generate a bootstrap bundle.",
      "Focus the cluster name field and press Tab through the form controls.",
    ],
    expectedResult:
      "Keyboard focus moves from cluster name to namespace to Helm release name to Generate bundle to Download archive.",
    edgeCondition:
      "Checks the owner can complete the bootstrap flow without leaving the keyboard.",
  }),
  mockScenario({
    id: "bootstrap-cluster-error-alert",
    title:
      "exposes the cluster lookup failure as an alert while leaving the form usable",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "accessibility", "error-state", "cluster"],
    route: "/bootstrap",
    template: "bootstrap-cluster-error-alert",
    preconditions: ["The company route succeeds, but the cluster route fails."],
    steps: [
      "Open `/bootstrap` while signed in.",
      "Inspect the support area and form after the cluster request fails.",
    ],
    expectedResult:
      "The support card exposes the failure through an alert while the form still renders default settings.",
    edgeCondition:
      "Confirms cluster support errors remain accessible without blocking bundle generation.",
  }),
  mockScenario({
    id: "bootstrap-mobile-generate-and-download",
    title: "generates a bundle and enables download on mobile viewport",
    domain: "bootstrap",
    tier: "tier-3-matrix",
    tags: ["bootstrap", "mobile", "download"],
    route: "/bootstrap",
    viewport: "mobile",
    template: "bootstrap-mobile-generate-and-download",
    preconditions: [
      "The owner is signed in and the bootstrap page loads on mobile.",
    ],
    steps: [
      "Open `/bootstrap` on a mobile viewport.",
      "Generate a bundle and inspect the bundle panel.",
    ],
    expectedResult:
      "Bundle info is visible and the download button is enabled on mobile.",
    edgeCondition:
      "Ensures the full generate-to-download flow works on narrow viewports.",
  }),
  catalogOnlyScenario({
    id: "bootstrap-download-filename-fallback",
    title:
      "falls back to the generated archive name when content-disposition is missing",
    domain: "bootstrap",
    tags: ["bootstrap", "download", "catalog-only"],
    route: "/bootstrap",
    template: "catalog-only",
    preconditions: [
      "The download route succeeds without a content-disposition header.",
    ],
    steps: ["Generate bundle metadata.", "Download the archive."],
    expectedResult:
      "The browser should use the bundle metadata archive name as the fallback filename.",
    edgeCondition:
      "Catalog-only because the current browser download assertion path focuses on server-provided filenames.",
  }),
  catalogOnlyScenario({
    id: "bootstrap-helm-chart-version-display",
    title: "shows the Helm chart version in bundle metadata",
    domain: "bootstrap",
    tags: ["bootstrap", "download", "catalog-only"],
    route: "/bootstrap",
    template: "catalog-only",
    preconditions: ["Bundle metadata includes a chart version field."],
    steps: [
      "Generate bundle metadata.",
      "Inspect the bundle panel for chart version.",
    ],
    expectedResult:
      "The Helm chart version is displayed in the bundle metadata panel.",
    edgeCondition:
      "Catalog-only because chart version display is planned but not yet implemented.",
  }),
  catalogOnlyScenario({
    id: "bootstrap-bundle-expiration",
    title: "documents bundle time-to-live behavior after generation",
    domain: "bootstrap",
    tags: ["bootstrap", "catalog-only"],
    route: "/bootstrap",
    template: "catalog-only",
    preconditions: ["A bundle has been generated with a TTL policy."],
    steps: ["Generate a bundle.", "Wait beyond the configured TTL period."],
    expectedResult:
      "The bundle metadata reflects the expiration and download is no longer available.",
    edgeCondition:
      "Catalog-only because bundle TTL enforcement requires server-side timing not available in mocked tests.",
  }),
];
