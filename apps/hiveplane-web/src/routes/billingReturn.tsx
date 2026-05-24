import { useEffect, useState } from "react";
import { useLocation } from "wouter";

import { apiRequest } from "../lib/api";
import { workspaceRoutes } from "../lib/routes";
import type { WorkspaceSession } from "../lib/session";
import styles from "./billingReturn.module.css";

interface BillingReturnRouteProps {
  session: WorkspaceSession | null;
}

interface BillingFinalizeResponse {
  state: "success" | "pending" | "failure";
  plan_id: string;
  subscription_status: string | null;
}

type ReturnState = {
  loading: boolean;
  heading: string;
  body: string;
  tone: "neutral" | "success" | "warning" | "danger";
};

function initialReturnState(session: WorkspaceSession | null): ReturnState {
  const params = new URLSearchParams(window.location.search);
  if (params.get("status") === "cancel") {
    return {
      loading: false,
      heading: "Checkout canceled",
      body: "The hosted billing flow was canceled before activation. You can restart from the homepage.",
      tone: "warning",
    };
  }

  if (!session) {
    return {
      loading: false,
      heading: "Sign in required",
      body: "The billing return route is public, but final verification still needs the owner session. Sign in again to finish activation.",
      tone: "warning",
    };
  }

  return {
    loading: true,
    heading: "Finalizing checkout",
    body: "Verifying the hosted billing result before the workspace continues.",
    tone: "neutral",
  };
}

export function BillingReturnRoute({ session }: BillingReturnRouteProps) {
  const [, navigate] = useLocation();
  const [view, setView] = useState<ReturnState>(() =>
    initialReturnState(session),
  );

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const status = params.get("status");

    if (status === "cancel" || !session) {
      return;
    }

    let active = true;

    async function finalize() {
      try {
        const response = await apiRequest<BillingFinalizeResponse>(
          "/billing/checkout/finalize",
          {
            method: "POST",
            body: {},
          },
        );
        if (!active) {
          return;
        }

        if (response.state === "success") {
          setView({
            loading: false,
            heading: "Subscription active",
            body: "Billing was confirmed and the workspace is ready.",
            tone: "success",
          });
          window.setTimeout(() => navigate(workspaceRoutes.dashboard), 1000);
          return;
        }

        if (response.state === "pending") {
          setView({
            loading: false,
            heading: "Subscription pending",
            body: "Iyzico accepted the checkout, but the subscription has not turned active yet. You can continue into the dashboard.",
            tone: "warning",
          });
          return;
        }

        setView({
          loading: false,
          heading: "Payment not completed",
          body: "The provider did not return an active subscription for this checkout session.",
          tone: "danger",
        });
      } catch (error) {
        if (!active) {
          return;
        }

        setView({
          loading: false,
          heading: "Verification failed",
          body:
            error instanceof Error
              ? error.message
              : "Unable to verify the hosted billing result.",
          tone: "danger",
        });
      }
    }

    void finalize();
    return () => {
      active = false;
    };
  }, [navigate, session]);

  return (
    <main className={styles["return-shell"]}>
      <section
        className={
          view.tone === "success"
            ? `${styles["return-card"]} ${styles["return-card-success"]}`
            : view.tone === "warning"
              ? `${styles["return-card"]} ${styles["return-card-warning"]}`
              : view.tone === "danger"
                ? `${styles["return-card"]} ${styles["return-card-danger"]}`
                : styles["return-card"]
        }
      >
        <p className="workspace-kicker">Billing return</p>
        <h1>{view.heading}</h1>
        <p className="workspace-intro">{view.body}</p>
        <div className={styles["return-actions"]}>
          <a
            className="primary-button"
            href={session ? workspaceRoutes.dashboard : workspaceRoutes.login}
          >
            {session ? "Open dashboard" : "Sign in"}
          </a>
          <a className="secondary-button" href="/">
            Back to homepage
          </a>
        </div>
      </section>
    </main>
  );
}
