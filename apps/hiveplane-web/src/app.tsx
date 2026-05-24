import { QueryClientProvider } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Route, Switch, useLocation } from "wouter";

import styles from "./app.module.css";

import { AppContextProvider } from "./lib/AppContext";
import { HistoryRoute } from "./routes/history";
import { AuditRoute } from "./routes/audit";
import { ApprovalsRoute } from "./routes/approvals";
import { ManifestsRoute } from "./routes/manifests";
import { BootstrapRoute } from "./routes/bootstrap";
import { LoginRoute } from "./routes/login";
import { ResourcesRoute } from "./routes/resources";
import { DashboardRoute } from "./routes/dashboard";
import { LlmRoute } from "./routes/llm";
import { QuotasRoute } from "./routes/quotas";
import { BillingReturnRoute } from "./routes/billingReturn";
import { DocsPlaceholderRoute } from "./routes/docs";
import {
  clearSession,
  loadCurrentSession,
  registerCompany,
  signIn,
  signOut,
  type WorkspaceSession,
} from "./lib/session";
import { redirectLegacyAppPath, workspaceRoutes } from "./lib/routes";
import { apiRequest } from "./lib/api";
import { workspaceQueryClient } from "./lib/workspace-query-client";
import {
  HomePage,
  type RegistrationInput,
} from "./features/marketing/HomePage";

export { workspaceRoutes } from "./lib/routes";

type AppState = {
  session: WorkspaceSession | null;
  bootstrapped: boolean;
  bootError: string | null;
  submitError: string | null;
  busy: boolean;
};

export function App() {
  const [location, navigate] = useLocation();
  const [state, setState] = useState<AppState>({
    session: null,
    bootstrapped: false,
    bootError: null,
    submitError: null,
    busy: true,
  });

  useEffect(() => {
    let active = true;

    async function bootstrap() {
      setState((current) => ({ ...current, busy: true, bootError: null }));
      try {
        const session = await loadCurrentSession();
        if (!active) {
          return;
        }

        setState((current) => ({
          ...current,
          session,
          bootstrapped: true,
          busy: false,
        }));
      } catch (error) {
        if (!active) {
          return;
        }

        setState((current) => ({
          ...current,
          session: null,
          bootstrapped: true,
          busy: false,
          bootError:
            error instanceof Error ? error.message : "Unable to load session.",
        }));
      }
    }

    void bootstrap();

    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    const redirectTarget = redirectLegacyAppPath(
      window.location.pathname,
      window.location.search,
      window.location.hash,
    );
    if (redirectTarget) {
      navigate(redirectTarget, { replace: true });
    }
  }, [navigate]);

  const publicRoutes: ReadonlySet<string> = new Set([
    workspaceRoutes.root,
    workspaceRoutes.pricing,
    workspaceRoutes.register,
    workspaceRoutes.docs,
    workspaceRoutes.docsGettingStarted,
    workspaceRoutes.docsApiReference,
    workspaceRoutes.login,
    workspaceRoutes.billingReturn,
  ]);
  const isProtectedRoute = !publicRoutes.has(location);

  useEffect(() => {
    if (!state.bootstrapped) {
      return;
    }

    if (state.session && location === workspaceRoutes.login) {
      navigate(workspaceRoutes.dashboard);
      return;
    }

    if (!state.session && isProtectedRoute) {
      navigate(workspaceRoutes.login);
    }
  }, [isProtectedRoute, location, navigate, state.bootstrapped, state.session]);

  async function handleSignIn(credentials: Parameters<typeof signIn>[0]) {
    setState((current) => ({
      ...current,
      busy: true,
      submitError: null,
    }));

    try {
      const session = await signIn(credentials);
      setState((current) => ({
        ...current,
        session,
        bootstrapped: true,
        busy: false,
        bootError: null,
        submitError: null,
      }));
      navigate(workspaceRoutes.dashboard);
    } catch (error) {
      setState((current) => ({
        ...current,
        busy: false,
        submitError: error instanceof Error ? error.message : "Sign in failed.",
      }));
    }
  }

  async function handleRegister(input: RegistrationInput) {
    setState((current) => ({
      ...current,
      busy: true,
      submitError: null,
    }));

    try {
      const session = await registerCompany({
        display_name: input.display_name,
        slug: input.slug,
        email: input.email,
        password: input.password,
      });
      setState((current) => ({
        ...current,
        session,
        bootstrapped: true,
        busy: false,
        bootError: null,
        submitError: null,
      }));

      try {
        const billing = await apiRequest<{ checkout_url: string }>(
          "/billing/checkout",
          {
            method: "POST",
            body: {
              plan_id: input.plan_id,
              buyer_name: input.buyer_name,
              phone: input.phone,
            },
          },
        );
        window.location.assign(billing.checkout_url);
        return { destination: "checkout" as const };
      } catch {
        navigate(workspaceRoutes.dashboard);
        return { destination: "dashboard" as const };
      }
    } catch (error) {
      setState((current) => ({
        ...current,
        busy: false,
        submitError:
          error instanceof Error ? error.message : "Registration failed.",
      }));
      throw error;
    }
  }

  async function handleSignOut() {
    setState((current) => ({
      ...current,
      busy: true,
      submitError: null,
    }));

    try {
      await signOut();
    } finally {
      clearSession();
      workspaceQueryClient.clear();
      setState((current) => ({
        ...current,
        session: null,
        bootstrapped: true,
        busy: false,
        bootError: null,
        submitError: null,
      }));
      navigate(workspaceRoutes.login);
    }
  }

  if (!state.bootstrapped) {
    return (
      <main
        className={styles["loading-shell"]}
        aria-busy="true"
        aria-live="polite"
        role="status"
      >
        <p className="workspace-kicker">Hiveplane workspace</p>
        <h1>Checking the hosted session.</h1>
        <p className="workspace-intro">
          The browser waits on <code>/v1/sessions/current</code> before it shows
          protected workspace content.
        </p>
      </main>
    );
  }

  return (
    <QueryClientProvider client={workspaceQueryClient}>
      {!state.session && location === workspaceRoutes.login ? (
        <LoginRoute
          error={state.bootError ?? state.submitError}
          loading={state.busy}
          onSignIn={handleSignIn}
        />
      ) : location === workspaceRoutes.root ? (
        <HomePage
          loading={state.busy}
          mode="overview"
          onRegister={handleRegister}
        />
      ) : location === workspaceRoutes.pricing ? (
        <HomePage
          loading={state.busy}
          mode="pricing"
          onRegister={handleRegister}
        />
      ) : location === workspaceRoutes.register ? (
        <HomePage
          loading={state.busy}
          mode="register"
          onRegister={handleRegister}
        />
      ) : location === workspaceRoutes.docs ? (
        <DocsPlaceholderRoute
          eyebrow="Documentation"
          title="Product documentation"
          body="Overview material for teams evaluating the hosted control plane."
        />
      ) : location === workspaceRoutes.docsGettingStarted ? (
        <DocsPlaceholderRoute
          eyebrow="Get started"
          title="Getting started"
          body="First-step setup notes for owner onboarding, plan selection, and workspace activation."
        />
      ) : location === workspaceRoutes.docsApiReference ? (
        <DocsPlaceholderRoute
          eyebrow="API reference"
          title="API reference"
          body="Reference placeholders for bootstrap, sessions, billing return, and hosted workspace endpoints."
        />
      ) : location === workspaceRoutes.billingReturn ? (
        <BillingReturnRoute session={state.session} />
      ) : state.session ? (
        <AppContextProvider
          value={{
            session: state.session,
            activePath: location,
            busy: state.busy,
            logout: handleSignOut,
          }}
        >
          <Switch>
            <Route
              path={workspaceRoutes.dashboard}
              component={DashboardRoute}
            />
            <Route
              path={`${workspaceRoutes.resources}*`}
              component={ResourcesRoute}
            />
            <Route path={workspaceRoutes.llm} component={LlmRoute} />
            <Route path={workspaceRoutes.quotas} component={QuotasRoute} />
            <Route
              path={`${workspaceRoutes.manifests}*`}
              component={ManifestsRoute}
            />
            <Route
              path={`${workspaceRoutes.bootstrap}*`}
              component={BootstrapRoute}
            />
            <Route
              path={workspaceRoutes.approvals}
              component={ApprovalsRoute}
            />
            <Route path={workspaceRoutes.history} component={HistoryRoute} />
            <Route path={workspaceRoutes.audit} component={AuditRoute} />
            <Route component={DashboardRoute} />
          </Switch>
        </AppContextProvider>
      ) : (
        <LoginRoute
          error={state.bootError ?? state.submitError}
          loading={state.busy}
          onSignIn={handleSignIn}
        />
      )}
    </QueryClientProvider>
  );
}
