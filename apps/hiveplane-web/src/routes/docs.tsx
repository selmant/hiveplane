import { Link } from "wouter";

import { workspaceRoutes } from "../lib/routes";
import styles from "../features/marketing/HomePage.module.css";

interface DocsRouteProps {
  title: string;
  body: string;
  eyebrow: string;
}

export function DocsPlaceholderRoute({ title, body, eyebrow }: DocsRouteProps) {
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
          <Link
            className={styles["nav-link"]}
            href={`${workspaceRoutes.pricing}?plan=growth#plans`}
          >
            Pricing
          </Link>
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
          <Link
            className="primary-button"
            href={`${workspaceRoutes.register}?plan=growth`}
          >
            Get started
          </Link>
        </div>
      </header>

      <section className={styles["docs-shell"]}>
        <div className={styles["docs-hero"]}>
          <p className={styles["section-kicker"]}>{eyebrow}</p>
          <h1>{title}</h1>
          <p className={styles["docs-body"]}>{body}</p>
        </div>

        <div className={styles["docs-placeholder-card"]}>
          <p className={styles["section-kicker"]}>Placeholder</p>
          <h2>Mock route ready for content.</h2>
          <p>
            This page exists to keep public-site navigation inside the app while
            the real documentation is being written.
          </p>
          <div className={styles["docs-actions"]}>
            <Link
              className="primary-button"
              href={`${workspaceRoutes.register}?plan=growth`}
            >
              Start registration
            </Link>
            <Link
              className={styles["ghost-link"]}
              href={`${workspaceRoutes.pricing}?plan=growth#plans`}
            >
              Review plans
            </Link>
          </div>
        </div>
      </section>
    </main>
  );
}
