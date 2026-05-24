import { useState, type FormEvent } from "react";
import { Link } from "wouter";

import { homepageCopy, marketingPlans } from "./marketingContent";
import styles from "./HomePage.module.css";
import { workspaceRoutes } from "../../lib/routes";

export interface RegistrationInput {
  display_name: string;
  slug: string;
  email: string;
  password: string;
  buyer_name: string;
  phone: string;
  plan_id: string;
}

export interface RegistrationResult {
  destination: "checkout" | "dashboard";
}

export interface HomePageProps {
  loading?: boolean;
  onRegister: (input: RegistrationInput) => Promise<RegistrationResult>;
  mode?: "overview" | "pricing" | "register";
}

const defaultPlanId =
  marketingPlans.find((plan) => plan.featured)?.id ?? marketingPlans[0].id;
type PlanId = (typeof marketingPlans)[number]["id"];

function initialPlanId(): PlanId {
  const params = new URLSearchParams(window.location.search);
  const requestedPlan = params.get("plan");
  return marketingPlans.some((plan) => plan.id === requestedPlan)
    ? (requestedPlan as PlanId)
    : defaultPlanId;
}

function normalizeSlug(value: string): string {
  return value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .replace(/-{2,}/g, "-");
}

export function HomePage({
  onRegister,
  loading = false,
  mode = "overview",
}: HomePageProps) {
  const [planId] = useState<PlanId>(initialPlanId);
  const [displayName, setDisplayName] = useState("");
  const [slug, setSlug] = useState("");
  const [buyerName, setBuyerName] = useState("");
  const [phone, setPhone] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);

    const normalizedSlug = normalizeSlug(slug || displayName);
    const normalizedEmail = email.trim().toLowerCase();

    if (!displayName.trim()) {
      setError("Enter a company name.");
      return;
    }
    if (!buyerName.trim()) {
      setError("Enter the billing contact name.");
      return;
    }
    if (!phone.trim()) {
      setError("Enter a phone number for Iyzico checkout.");
      return;
    }
    if (!normalizedEmail.includes("@")) {
      setError("Enter a valid work email.");
      return;
    }
    if (!normalizedSlug) {
      setError("Enter a valid workspace slug.");
      return;
    }
    if (!password.trim()) {
      setError("Enter an owner password.");
      return;
    }

    try {
      await onRegister({
        display_name: displayName.trim(),
        slug: normalizedSlug,
        email: normalizedEmail,
        password,
        buyer_name: buyerName.trim(),
        phone: phone.trim(),
        plan_id: planId,
      });
    } catch (submitError) {
      setError(
        submitError instanceof Error
          ? submitError.message
          : "Registration failed.",
      );
    }
  }

  return (
    <main className={styles["home-shell"]}>
      <header className={styles["topbar"]}>
        <Link className={styles["brand-lockup"]} href={workspaceRoutes.root}>
          <strong className={styles["brand"]}>Hiveplane</strong>
          <span className={styles["brand-note"]}>
            Hosted cluster operations
          </span>
        </Link>

        <nav className={styles["page-nav"]} aria-label="Page navigation">
          {mode === "pricing" ? (
            <a className={styles["nav-link"]} href="#plans">
              Pricing
            </a>
          ) : (
            <Link
              className={styles["nav-link"]}
              href={`${workspaceRoutes.pricing}?plan=${planId}#plans`}
            >
              Pricing
            </Link>
          )}
          <Link
            className={styles["nav-link"]}
            href={workspaceRoutes.docsGettingStarted}
          >
            Get started
          </Link>
          <Link className={styles["nav-link"]} href={workspaceRoutes.docs}>
            Documentation
          </Link>
        </nav>

        <div className={styles["topbar-actions"]}>
          <Link className={styles["ghost-link"]} href={workspaceRoutes.login}>
            Sign in
          </Link>
          {mode === "register" ? (
            <Link
              className="primary-button"
              href={`${workspaceRoutes.pricing}?plan=${planId}#plans`}
            >
              View plans
            </Link>
          ) : (
            <Link
              className="primary-button"
              href={`${workspaceRoutes.register}?plan=${planId}`}
            >
              Get started
            </Link>
          )}
        </div>
      </header>

      {mode === "overview" ? (
        <>
          <section className={styles["hero"]}>
            <div className={styles["hero-copy"]}>
              <p className={styles["eyebrow"]}>{homepageCopy.eyebrow}</p>
              <h1>{homepageCopy.heroTitle}</h1>
              <p className={styles["hero-body"]}>{homepageCopy.heroBody}</p>

              <div className={styles["hero-actions"]}>
                <Link
                  className="primary-button"
                  href={`${workspaceRoutes.register}?plan=${planId}`}
                >
                  Start registration
                </Link>
                <Link
                  className={styles["ghost-link"]}
                  href={`${workspaceRoutes.pricing}?plan=${planId}#plans`}
                >
                  Review plans
                </Link>
              </div>

              <ul className={styles["trust-list"]}>
                {homepageCopy.trustPoints.map((point) => (
                  <li key={point}>{point}</li>
                ))}
              </ul>
            </div>
          </section>
        </>
      ) : mode === "pricing" ? (
        <section id="plans" className={styles["pricing-section"]}>
          <div className={styles["pricing-hero"]}>
            <p className={styles["section-kicker"]}>Pricing</p>
            <h1>Choose the operating lane that fits your team.</h1>
            <p className={styles["pricing-body"]}>
              Start with a hosted workspace, then move into billing and owner
              onboarding for the plan you choose.
            </p>
          </div>

          <div className={styles["section-heading"]}>
            <p className={styles["section-kicker"]}>Plans</p>
            <h2>Choose a tier, then move into a dedicated onboarding route.</h2>
          </div>

          <div className={styles["pricing-grid"]}>
            {marketingPlans.map((plan) => (
              <article
                key={plan.id}
                className={
                  plan.id === planId
                    ? `${styles["pricing-card"]} ${styles["pricing-card-active"]}`
                    : plan.featured
                      ? `${styles["pricing-card"]} ${styles["pricing-card-featured"]}`
                      : styles["pricing-card"]
                }
              >
                <div>
                  <p className={styles["plan-name"]}>{plan.name}</p>
                  <h3>{plan.priceLabel}</h3>
                  <p>{plan.description}</p>
                </div>
                <ul>
                  {plan.highlights.map((highlight) => (
                    <li key={highlight}>{highlight}</li>
                  ))}
                </ul>
                <Link
                  className={
                    plan.id === planId ? "primary-button" : "secondary-button"
                  }
                  href={`${workspaceRoutes.register}?plan=${plan.id}`}
                >
                  {plan.id === planId ? "Continue with plan" : "Choose plan"}
                </Link>
              </article>
            ))}
          </div>
        </section>
      ) : (
        <section id="register" className={styles["register-shell"]}>
          <div className={styles["register-header"]}>
            <p className={styles["section-kicker"]}>Register</p>
            <h1>Create your company workspace.</h1>
            <p className={styles["register-subtitle"]}>
              Owner access starts first. Billing handoff follows after account
              creation.
            </p>
          </div>
          <form
            className={styles["register-form"]}
            onSubmit={(event) => {
              void handleSubmit(event);
            }}
          >
            <div className={styles["selected-plan"]}>
              <span>Selected plan</span>
              <strong>
                {marketingPlans.find((plan) => plan.id === planId)?.name} ·{" "}
                {marketingPlans.find((plan) => plan.id === planId)?.priceLabel}
              </strong>
            </div>

            <label className="field">
              <span>Company name</span>
              <input
                name="display_name"
                value={displayName}
                disabled={loading}
                onChange={(event) => {
                  setDisplayName(event.target.value);
                  if (!slug.trim()) {
                    setSlug(normalizeSlug(event.target.value));
                  }
                }}
              />
            </label>

            <label className="field">
              <span>Workspace slug</span>
              <input
                name="slug"
                value={slug}
                disabled={loading}
                onChange={(event) => setSlug(normalizeSlug(event.target.value))}
              />
            </label>

            <label className="field">
              <span>Billing contact</span>
              <input
                name="buyer_name"
                value={buyerName}
                disabled={loading}
                onChange={(event) => setBuyerName(event.target.value)}
              />
            </label>

            <label className="field">
              <span>Phone</span>
              <input
                name="phone"
                value={phone}
                disabled={loading}
                onChange={(event) => setPhone(event.target.value)}
              />
            </label>

            <label className="field">
              <span>Work email</span>
              <input
                name="email"
                type="email"
                autoComplete="email"
                value={email}
                disabled={loading}
                onChange={(event) => setEmail(event.target.value)}
              />
            </label>

            <label className="field">
              <span>Owner password</span>
              <input
                name="password"
                type="password"
                autoComplete="new-password"
                value={password}
                disabled={loading}
                onChange={(event) => setPassword(event.target.value)}
              />
            </label>

            {error ? (
              <p className="form-error" role="alert">
                {error}
              </p>
            ) : null}

            <button className="primary-button" type="submit" disabled={loading}>
              {loading ? "Starting account..." : "Register and continue"}
            </button>

            <Link
              className={styles["register-link"]}
              href={`${workspaceRoutes.pricing}?plan=${planId}#plans`}
            >
              Compare plans
            </Link>
          </form>
        </section>
      )}

      <footer className={styles["footer"]} aria-label="Footer">
        <div className={styles["footer-brand"]}>
          <strong>Hiveplane</strong>
          <p>Operational clarity for hosted agent control planes.</p>
        </div>

        <div className={styles["footer-links"]}>
          <Link href={workspaceRoutes.docs}>Documentation</Link>
          <Link href={workspaceRoutes.docsGettingStarted}>Get started</Link>
          <Link href={workspaceRoutes.docsApiReference}>API reference</Link>
          <Link href={`${workspaceRoutes.pricing}?plan=growth#plans`}>
            Pricing
          </Link>
          <Link href={workspaceRoutes.login}>Sign in</Link>
          <a href={`mailto:${homepageCopy.contactEmail}`}>Contact</a>
        </div>
      </footer>
    </main>
  );
}
