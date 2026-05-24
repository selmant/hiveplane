import { mockScenario, catalogOnlyScenario, viewportLabel } from "./shared.mjs";

const defaultPassword = "correct horse battery staple";
const longPassword = "p".repeat(256);
const emailWithTrailingWhitespace = "  OWNER@Example.com  ";
const passwordWithTrailingWhitespace = `${defaultPassword}   `;

export const authScenarios = [
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-sign-in-success-${viewport}`,
      title: `signs in from the ${viewportLabel(viewport)} login form`,
      domain: "auth",
      tier: "tier-2-regression",
      tags: ["auth", "session", "navigation", viewport],
      route: "/login",
      viewport,
      template: "auth-login-success",
      params: { viewport },
      preconditions: ["The workspace starts without a session cookie."],
      steps: [
        "Open `/login`.",
        "Submit valid owner credentials through the sign-in form.",
        "Wait for the protected workspace to render.",
      ],
      expectedResult:
        "The browser lands on the dashboard, shows the company session, and keeps authenticated workspace content visible.",
      edgeCondition:
        "Also verifies the shell navigation is usable at the selected viewport size.",
    }),
  ),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-invalid-email-${viewport}`,
      title: `shows client validation for an invalid email on ${viewportLabel(viewport)}`,
      domain: "auth",
      tier: "tier-2-regression",
      tags: ["auth", "validation", viewport],
      route: "/login",
      viewport,
      template: "auth-login-validation",
      params: { field: "email" },
      preconditions: [
        "The login form is visible and no request should be sent yet.",
      ],
      steps: [
        "Open `/login`.",
        "Submit the form with an invalid email address.",
      ],
      expectedResult:
        "The form shows the client-side email validation message.",
      edgeCondition:
        "Prevents avoidable API requests for malformed credentials on both desktop and mobile layouts.",
    }),
  ),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-missing-password-${viewport}`,
      title: `shows client validation for a blank password on ${viewportLabel(viewport)}`,
      domain: "auth",
      tier: "tier-2-regression",
      tags: ["auth", "validation", viewport],
      route: "/login",
      viewport,
      template: "auth-login-validation",
      params: { field: "password" },
      preconditions: [
        "The login form is visible and email passes client validation.",
      ],
      steps: [
        "Open `/login`.",
        "Submit the form with a valid email and a blank password.",
      ],
      expectedResult: "The form blocks submission and asks for the password.",
      edgeCondition:
        "Covers blank password handling without relying on server-side validation to reject the request.",
    }),
  ),
  mockScenario({
    id: "auth-email-normalization",
    title: "normalizes mixed-case email input before the session is displayed",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "session"],
    route: "/login",
    template: "auth-login-normalize-email",
    preconditions: [
      "The mock session fixture uses a lower-cased email identity.",
    ],
    steps: [
      "Open `/login`.",
      "Submit the form with uppercase characters in the email address.",
    ],
    expectedResult:
      "The session area shows the normalized lower-cased owner email after login succeeds.",
    edgeCondition:
      "Confirms the client follows the hosted auth route normalization contract.",
  }),
  mockScenario({
    id: "auth-redirect-authenticated-login",
    title: "redirects an authenticated owner away from `/login`",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "session", "navigation"],
    route: "/login",
    template: "auth-login-redirect-authenticated",
    preconditions: [
      "A hosted session already exists before the browser loads `/login`.",
    ],
    steps: [
      "Install a pre-authenticated mock session.",
      "Open `/login` directly.",
    ],
    expectedResult:
      "The app redirects to the dashboard instead of rendering the login form.",
    edgeCondition:
      "Protects against stale bookmarked login URLs causing an unnecessary sign-in prompt.",
  }),
  ...[
    "/resources",
    "/bootstrap",
    "/history",
    "/audit",
    "/manifests?kind=AgentTask&namespace=default&name=task-a",
  ].map((route) =>
    mockScenario({
      id: `auth-protected-redirect-${route
        .replace(/[^a-z0-9]+/gi, "-")
        .replace(/^-|-$/g, "")
        .toLowerCase()}`,
      title: `redirects an unauthenticated owner from protected route \`${route}\``,
      domain: "auth",
      tier: "tier-2-regression",
      tags: ["auth", "session", "navigation"],
      route,
      template: "auth-protected-route-redirect",
      params: { route },
      preconditions: ["No active session exists at bootstrap."],
      steps: [
        `Open \`${route}\` directly.`,
        "Let app bootstrap request the current session.",
      ],
      expectedResult:
        "The browser is redirected to `/login` before protected content renders.",
      edgeCondition:
        "Confirms protected routes consistently enforce session bootstrap before exposing workspace data.",
    }),
  ),
  mockScenario({
    id: "auth-session-refresh",
    title: "keeps the owner session active across a full page refresh",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "session"],
    route: "/login",
    template: "auth-session-refresh",
    preconditions: [
      "The owner can sign in successfully through the hosted session route.",
    ],
    steps: [
      "Sign in through `/login`.",
      "Reload the page after the dashboard renders.",
    ],
    expectedResult:
      "The dashboard reloads without bouncing back to `/login`, and the session identity stays visible.",
    edgeCondition:
      "Validates the cookie-backed session bootstrap path rather than only the in-memory React state.",
  }),
  mockScenario({
    id: "auth-server-error",
    title: "shows the hosted error returned by the sign-in route",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "error-state"],
    route: "/login",
    template: "auth-login-server-error",
    preconditions: [
      "The hosted session create route rejects valid credentials.",
    ],
    steps: ["Open `/login`.", "Submit valid credentials."],
    expectedResult:
      "The error text from the hosted API is rendered in the form feedback area.",
    edgeCondition:
      "Covers wrong-password or generic auth rejection paths without relying on client validation.",
  }),
  mockScenario({
    id: "auth-boot-error",
    title:
      "renders the boot error state when session bootstrap fails unexpectedly",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "error-state", "session"],
    route: "/",
    template: "auth-boot-error",
    preconditions: [
      "The session bootstrap route returns an unexpected server failure.",
    ],
    steps: [
      "Open `/` without an active browser session.",
      "Wait for the boot request to fail.",
    ],
    expectedResult:
      "The workspace shows the boot error instead of looping forever or silently redirecting.",
    edgeCondition:
      "Separates unexpected bootstrap failures from expected 401 redirects to login.",
  }),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-sign-out-${viewport}`,
      title: `signs out cleanly from the ${viewportLabel(viewport)} shell`,
      domain: "auth",
      tier: "tier-2-regression",
      tags: ["auth", "session", "navigation", viewport],
      route: "/",
      viewport,
      template: "auth-sign-out",
      params: { deleteFails: false },
      preconditions: ["An owner session is already active."],
      steps: [
        "Load the protected workspace while signed in.",
        "Use the shell sign-out button.",
      ],
      expectedResult:
        "The browser returns to `/login` and the sign-in form is visible again.",
      edgeCondition:
        "Covers both desktop and mobile shell layouts for the primary session exit path.",
    }),
  ),
  mockScenario({
    id: "auth-sign-out-delete-failure",
    title: "clears browser session state even when the logout route fails",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "error-state", "session"],
    route: "/",
    template: "auth-sign-out",
    params: { deleteFails: true },
    preconditions: [
      "An owner session is active, but the hosted logout route returns an error.",
    ],
    steps: [
      "Load the dashboard with an active session.",
      "Trigger sign-out while the delete call fails.",
    ],
    expectedResult:
      "The shell still clears local session state and returns the browser to `/login`.",
    edgeCondition:
      "Verifies the explicit fallback in `handleSignOut` instead of assuming the network call always succeeds.",
  }),
  mockScenario({
    id: "auth-keyboard-submit",
    title: "submits the login form by pressing Enter on the password field",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "keyboard", "session"],
    route: "/login",
    template: "auth-keyboard-submit",
    preconditions: ["The login form is visible and credentials are filled."],
    steps: [
      "Open `/login`.",
      "Fill valid credentials.",
      "Press Enter on the password field instead of clicking Sign in.",
    ],
    expectedResult: "The form submits and the browser lands on the dashboard.",
    edgeCondition:
      "Verifies keyboard-driven form submission as an alternative to button click.",
  }),
  mockScenario({
    id: "auth-long-email",
    title: "signs in with a 200-character email address",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "session", "edge-case"],
    route: "/login",
    template: "auth-long-email",
    preconditions: ["The mock session always accepts any email."],
    steps: [
      "Open `/login`.",
      "Submit a 200-character email address with a valid password.",
    ],
    expectedResult: "The login completes and the dashboard heading is visible.",
    edgeCondition:
      "Covers unusually long email inputs that could break layout or validation.",
  }),
  mockScenario({
    id: "auth-special-chars-email",
    title: "signs in with an email containing a plus character",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "session", "edge-case"],
    route: "/login",
    template: "auth-special-chars-email",
    preconditions: ["The mock session accepts any well-formed email."],
    steps: [
      "Open `/login`.",
      "Submit an email with a `+` alias like `owner+test@example.com`.",
    ],
    expectedResult: "The login succeeds and the dashboard is visible.",
    edgeCondition:
      "Covers email sub-addressing which some validation regexes incorrectly reject.",
  }),
  mockScenario({
    id: "auth-empty-form-submit",
    title:
      "shows validation when submitting the login form with both fields empty",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "validation"],
    route: "/login",
    template: "auth-empty-form-submit",
    preconditions: ["The login form is visible with no pre-filled values."],
    steps: ["Open `/login`.", "Click Sign in without filling any field."],
    expectedResult: "The email validation alert appears.",
    edgeCondition:
      "Ensures the client blocks fully empty submissions before any API call.",
  }),
  mockScenario({
    id: "auth-password-field-type",
    title: "confirms the password field uses the password input type",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "accessibility"],
    route: "/login",
    template: "auth-password-field-type",
    preconditions: ["The login form is rendered."],
    steps: ["Open `/login`.", "Inspect the password field's type attribute."],
    expectedResult: 'The password field has `type="password"` to mask input.',
    edgeCondition:
      "Guards against accidental type regressions that would expose passwords on screen.",
  }),
  mockScenario({
    id: "auth-sign-in-button-disabled-during-submit",
    title: "disables the sign-in button while the session request is in flight",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "loading-state"],
    route: "/login",
    template: "auth-sign-in-button-disabled-during-submit",
    preconditions: ["The session create route is artificially delayed."],
    steps: [
      "Open `/login`.",
      "Fill valid credentials and click Sign in.",
      "Immediately check the button state while the request is in flight.",
    ],
    expectedResult:
      "The Sign in button is disabled or shows a loading indicator during submission.",
    edgeCondition:
      "Prevents double-submit by verifying the button is not clickable during the API call.",
  }),
  mockScenario({
    id: "auth-network-abort-sign-in",
    title: "shows an error when the sign-in network request is aborted",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "error-state", "network"],
    route: "/login",
    template: "auth-network-abort-sign-in",
    preconditions: [
      "The session create route aborts with a connection failure.",
    ],
    steps: ["Open `/login`.", "Fill valid credentials and submit."],
    expectedResult:
      "An error alert is shown indicating the sign-in request failed.",
    edgeCondition:
      "Covers network-level failures that bypass HTTP status handling.",
  }),
  mockScenario({
    id: "auth-form-aria-labels",
    title: "verifies the login form has proper ARIA labels and structure",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "accessibility"],
    route: "/login",
    template: "auth-form-aria-labels",
    preconditions: ["The login form is rendered."],
    steps: [
      "Open `/login`.",
      "Assert the sign-in heading, email label, and password label are present.",
    ],
    expectedResult:
      "All expected ARIA landmarks and labels exist on the login form.",
    edgeCondition: "Catches accessibility regressions in form labeling.",
  }),
  mockScenario({
    id: "auth-sign-in-then-navigate-away",
    title: "navigates to /resources after signing in",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "navigation"],
    route: "/login",
    template: "auth-sign-in-then-navigate-away",
    preconditions: [
      "The owner can sign in and the resources route is accessible.",
    ],
    steps: ["Sign in through `/login`.", "Navigate to `/resources`."],
    expectedResult:
      "The URL changes to `/resources` and resource content is visible.",
    edgeCondition:
      "Verifies post-login navigation works beyond just the initial dashboard landing.",
  }),
  mockScenario({
    id: "auth-double-sign-in-click",
    title: "handles rapid double-click on the sign-in button gracefully",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "edge-case"],
    route: "/login",
    template: "auth-double-sign-in-click",
    preconditions: ["The login form is ready with valid credentials."],
    steps: [
      "Open `/login`.",
      "Fill valid credentials.",
      "Click Sign in twice rapidly.",
    ],
    expectedResult: "The browser lands on the dashboard without errors.",
    edgeCondition:
      "Ensures idempotent form handling under rapid user interaction.",
  }),
  mockScenario({
    id: "auth-redirect-preserves-session-email",
    title: "shows the session email in the shell heading after sign-in",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "session"],
    route: "/login",
    template: "auth-redirect-preserves-session-email",
    preconditions: ["The mock session fixture has a known email identity."],
    steps: [
      "Sign in through `/login`.",
      "Check the shell heading for the session email.",
    ],
    expectedResult:
      "The session email from the fixture is displayed in the shell heading.",
    edgeCondition:
      "Confirms session identity is propagated to the UI after redirect.",
  }),
  mockScenario({
    id: "auth-protected-redirect-quotas",
    title: "redirects an unauthenticated owner from protected route `/quotas`",
    domain: "auth",
    tier: "tier-2-regression",
    tags: ["auth", "session", "navigation"],
    route: "/quotas",
    template: "auth-protected-route-redirect",
    params: { route: "/quotas" },
    preconditions: ["No active session exists at bootstrap."],
    steps: [
      "Open `/quotas` directly.",
      "Let app bootstrap request the current session.",
    ],
    expectedResult:
      "The browser is redirected to `/login` before protected content renders.",
    edgeCondition:
      "Confirms protected routes consistently enforce session bootstrap before exposing workspace data.",
  }),
  mockScenario({
    id: "auth-sign-out-then-protected-route",
    title:
      "redirects to login when navigating to a protected route after sign-out",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "session", "navigation"],
    route: "/",
    template: "auth-sign-out-then-protected-route",
    preconditions: [
      "An owner session is active and sign-out completes cleanly.",
    ],
    steps: [
      "Load the dashboard with an active session.",
      "Sign out.",
      "Navigate to `/resources`.",
    ],
    expectedResult:
      "The browser redirects to `/login` instead of showing protected content.",
    edgeCondition:
      "Verifies session teardown prevents access to protected routes immediately after sign-out.",
  }),
  mockScenario({
    id: "auth-rapid-sign-in-out",
    title: "handles rapid sign-in, sign-out, sign-in cycle correctly",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "session", "edge-case"],
    route: "/login",
    template: "auth-rapid-sign-in-out",
    preconditions: [
      "The mock session supports multiple sign-in and sign-out cycles.",
    ],
    steps: [
      "Sign in through `/login`.",
      "Sign out immediately.",
      "Sign in again.",
    ],
    expectedResult:
      "The final state is the authenticated dashboard with the session visible.",
    edgeCondition:
      "Covers rapid session lifecycle transitions that could leave stale state.",
  }),
  mockScenario({
    id: "auth-keyboard-submit-mobile",
    title:
      "submits the mobile login form by pressing Enter on the password field",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "keyboard", "session", "mobile"],
    route: "/login",
    viewport: "mobile",
    template: "auth-keyboard-submit",
    preconditions: [
      "The mobile login form is visible and credentials are filled.",
    ],
    steps: [
      "Open `/login` on the mobile viewport.",
      "Fill valid credentials.",
      "Press Enter on the password field instead of tapping Sign in.",
    ],
    expectedResult: "The form submits and the browser lands on the dashboard.",
    edgeCondition:
      "Extends keyboard submission coverage to the compact mobile layout.",
  }),
  mockScenario({
    id: "auth-empty-form-submit-mobile",
    title:
      "shows validation when submitting the mobile login form with both fields empty",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "validation", "mobile"],
    route: "/login",
    viewport: "mobile",
    template: "auth-empty-form-submit",
    preconditions: [
      "The mobile login form is visible with no pre-filled values.",
    ],
    steps: [
      "Open `/login` on the mobile viewport.",
      "Tap Sign in without filling any field.",
    ],
    expectedResult: "The email validation alert appears.",
    edgeCondition:
      "Checks compact-layout validation without depending on desktop-only affordances.",
  }),
  mockScenario({
    id: "auth-sign-in-button-disabled-during-submit-mobile",
    title:
      "disables the mobile sign-in button while the session request is in flight",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "loading-state", "mobile"],
    route: "/login",
    viewport: "mobile",
    template: "auth-sign-in-button-disabled-during-submit",
    preconditions: ["The mobile session create route is artificially delayed."],
    steps: [
      "Open `/login` on the mobile viewport.",
      "Fill valid credentials and tap Sign in.",
      "Immediately check the button state while the request is in flight.",
    ],
    expectedResult:
      "The Sign in button is disabled or shows a loading indicator during submission.",
    edgeCondition:
      "Verifies the compact auth form still prevents double-submit while loading.",
  }),
  mockScenario({
    id: "auth-network-abort-sign-in-mobile",
    title: "shows an error when the mobile sign-in request is aborted",
    domain: "auth",
    tier: "tier-3-matrix",
    tags: ["auth", "error-state", "network", "mobile"],
    route: "/login",
    viewport: "mobile",
    template: "auth-network-abort-sign-in",
    preconditions: [
      "The mobile session create route aborts with a connection failure.",
    ],
    steps: [
      "Open `/login` on the mobile viewport.",
      "Fill valid credentials and submit.",
    ],
    expectedResult:
      "An error alert is shown indicating the sign-in request failed.",
    edgeCondition:
      "Confirms network failures are still visible on the compact auth layout.",
  }),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-trailing-whitespace-email-${viewport}`,
      title: `normalizes trailing whitespace around the email field on ${viewportLabel(viewport)}`,
      domain: "auth",
      tier: "tier-3-matrix",
      tags: ["auth", "edge-case", "session", viewport],
      route: "/login",
      viewport,
      template: "auth-login-credential-payload",
      params: {
        email: emailWithTrailingWhitespace,
        password: defaultPassword,
        expectedEmail: "owner@example.com",
        expectedPassword: defaultPassword,
      },
      preconditions: [
        "The hosted session create route echoes the submitted email in the mock response.",
      ],
      steps: [
        "Open `/login`.",
        "Fill the email field with surrounding whitespace and mixed casing.",
        "Submit valid credentials.",
      ],
      expectedResult:
        "The client submits a trimmed, lower-cased email and lands on the dashboard.",
      edgeCondition:
        "Confirms pasted credentials with extra whitespace still normalize before the API request.",
    }),
  ),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-trailing-whitespace-password-${viewport}`,
      title: `preserves trailing whitespace in the password field on ${viewportLabel(viewport)}`,
      domain: "auth",
      tier: "tier-3-matrix",
      tags: ["auth", "edge-case", "session", viewport],
      route: "/login",
      viewport,
      template: "auth-login-credential-payload",
      params: {
        email: "owner@example.com",
        password: passwordWithTrailingWhitespace,
        expectedEmail: "owner@example.com",
        expectedPassword: passwordWithTrailingWhitespace,
      },
      preconditions: [
        "The hosted session create route accepts any non-empty password.",
      ],
      steps: [
        "Open `/login`.",
        "Fill the password field with valid text plus trailing whitespace.",
        "Submit the form.",
      ],
      expectedResult:
        "The client keeps the password text intact and signs in successfully.",
      edgeCondition:
        "Documents the current client behavior where password input is only trimmed for blank checks.",
    }),
  ),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-long-password-${viewport}`,
      title: `signs in with a 256-character password from the ${viewportLabel(viewport)} login form`,
      domain: "auth",
      tier: "tier-3-matrix",
      tags: ["auth", "edge-case", "session", viewport],
      route: "/login",
      viewport,
      template: "auth-login-credential-payload",
      params: {
        email: "owner@example.com",
        password: longPassword,
        expectedEmail: "owner@example.com",
        expectedPassword: longPassword,
      },
      preconditions: [
        "The hosted session create route accepts any non-empty password.",
      ],
      steps: [
        "Open `/login`.",
        "Fill a 256-character password.",
        "Submit valid credentials.",
      ],
      expectedResult:
        "The login succeeds and the full password is sent to the hosted session route.",
      edgeCondition:
        "Covers long secrets that could be truncated by input or request serialization.",
    }),
  ),
  ...["desktop", "mobile"].map((viewport) =>
    mockScenario({
      id: `auth-form-autocomplete-attributes-${viewport}`,
      title: `verifies login autocomplete attributes on the ${viewportLabel(viewport)} form`,
      domain: "auth",
      tier: "tier-3-matrix",
      tags: ["auth", "accessibility", viewport],
      route: "/login",
      viewport,
      template: "auth-form-autocomplete-attributes",
      preconditions: ["The login form is rendered."],
      steps: ["Open `/login`.", "Inspect the email and password inputs."],
      expectedResult:
        'The email field uses `autocomplete="email"` and the password field uses `autocomplete="current-password"`.',
      edgeCondition:
        "Protects browser and password-manager autofill behavior on both desktop and mobile layouts.",
    }),
  ),
  catalogOnlyScenario({
    id: "auth-csrf-token-validation",
    title: "validates CSRF token on session mutation requests",
    domain: "auth",
    tags: ["auth", "security", "catalog-only"],
    route: "/login",
    template: "catalog-only",
    preconditions: ["The hosted session create route enforces CSRF tokens."],
    steps: ["Submit a sign-in request without a valid CSRF token."],
    expectedResult:
      "The server rejects the request with a 403 or appropriate CSRF error.",
    edgeCondition: "Documents CSRF protection for session mutation endpoints.",
  }),
  catalogOnlyScenario({
    id: "auth-concurrent-sessions",
    title:
      "documents multi-tab session behavior when signed in from multiple tabs",
    domain: "auth",
    tags: ["auth", "session", "catalog-only"],
    route: "/",
    template: "catalog-only",
    preconditions: [
      "The owner is signed in from two browser tabs simultaneously.",
    ],
    steps: ["Open the workspace in two tabs.", "Sign out from one tab."],
    expectedResult:
      "The other tab should detect the session change and redirect to login.",
    edgeCondition:
      "Documents desired cross-tab session synchronization behavior.",
  }),
  catalogOnlyScenario({
    id: "auth-rate-limit-sign-in",
    title: "documents rate limiting behavior on repeated sign-in attempts",
    domain: "auth",
    tags: ["auth", "security", "catalog-only"],
    route: "/login",
    template: "catalog-only",
    preconditions: ["The hosted session route enforces rate limits."],
    steps: ["Submit many sign-in requests in rapid succession."],
    expectedResult:
      "The server returns a 429 status and the UI shows a rate-limit message.",
    edgeCondition:
      "Documents rate-limiting protection on the authentication endpoint.",
  }),
  catalogOnlyScenario({
    id: "auth-session-expired-mid-navigation",
    title:
      "redirects to login if a protected query returns 401 after bootstrap",
    domain: "auth",
    tags: ["auth", "session", "catalog-only"],
    route: "/resources",
    template: "catalog-only",
    preconditions: [
      "Initial bootstrap succeeds, but later protected queries become unauthorized.",
    ],
    steps: [
      "Load a protected route.",
      "Invalidate the session during a subsequent data fetch.",
    ],
    expectedResult:
      "The shell should redirect back to login and clear stale session cache.",
    edgeCondition:
      "Documents a desired future scenario for query-time authorization expiry handling.",
  }),
  catalogOnlyScenario({
    id: "auth-bounced-deep-link-after-login",
    title:
      "restores the originally requested protected route after successful login",
    domain: "auth",
    tags: ["auth", "navigation", "catalog-only"],
    route: "/resources?kind=AgentTask&mode=create",
    template: "catalog-only",
    preconditions: [
      "An unauthenticated user deep-links into a protected editor route.",
    ],
    steps: [
      "Open the protected route while signed out.",
      "Complete login successfully.",
    ],
    expectedResult:
      "The browser should restore the intended route after auth succeeds.",
    edgeCondition:
      "This is catalog-only because the current app always returns to the dashboard root.",
  }),
];
