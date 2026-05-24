import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { useLocation } from "wouter";

import { useAppContext } from "../../lib/AppContext";
import { workspaceRoutes } from "../../lib/routes";
import styles from "./AppShell.module.css";

export interface AppShellProps {
  pageEyebrow: string;
  pageTitle: string;
  pageDescription: string;
  children: ReactNode;
}

type WorkspaceNavItem = {
  label: string;
  path: string | null;
  description: string;
};

const workspaceNav: WorkspaceNavItem[] = [
  {
    label: "Dashboard",
    path: workspaceRoutes.dashboard,
    description: "Company and cluster summaries",
  },
  {
    label: "Resources",
    path: workspaceRoutes.resources,
    description: "Desired-state browse views",
  },
  {
    label: "LLM",
    path: workspaceRoutes.llm,
    description: "Secret refs and model profiles",
  },
  {
    label: "Bootstrap",
    path: workspaceRoutes.bootstrap,
    description: "Bootstrap settings and bundle downloads",
  },
  {
    label: "Approvals",
    path: workspaceRoutes.approvals,
    description: "Human review queue",
  },
  {
    label: "Audit",
    path: workspaceRoutes.audit,
    description: "Hosted audit events",
  },
];

function isCurrentPath(activePath: string, path: string): boolean {
  return (
    activePath === path ||
    (path === workspaceRoutes.dashboard && activePath === "")
  );
}

type Theme = "dark" | "light";

const themeStorageKey = "hiveplane-theme";

function readStoredThemeValue(): string | null {
  try {
    return typeof localStorage.getItem === "function"
      ? localStorage.getItem(themeStorageKey)
      : null;
  } catch {
    return null;
  }
}

function writeStoredThemeValue(theme: Theme): void {
  try {
    if (typeof localStorage.setItem === "function") {
      localStorage.setItem(themeStorageKey, theme);
    }
  } catch {
    // Theme persistence is optional; the UI should still render.
  }
}

function writeThemeColor(theme: Theme): void {
  const meta = document.querySelector('meta[name="theme-color"]');
  meta?.setAttribute("content", theme === "light" ? "#f7f8fa" : "#08090B");
}

function getStoredTheme(): Theme | null {
  const storedTheme = readStoredThemeValue();

  return storedTheme === "dark" || storedTheme === "light" ? storedTheme : null;
}

function getPreferredTheme(): Theme {
  const storedTheme = getStoredTheme();

  if (storedTheme) {
    return storedTheme;
  }

  if (typeof window.matchMedia !== "function") {
    return "light";
  }

  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

export function AppShell({
  pageEyebrow,
  pageTitle,
  pageDescription,
  children,
}: AppShellProps) {
  const { session, activePath, busy, logout } = useAppContext();
  const [, navigate] = useLocation();
  const [theme, setTheme] = useState<Theme>(() => getPreferredTheme());

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    writeStoredThemeValue(theme);
    writeThemeColor(theme);
  }, [theme]);

  useEffect(() => {
    if (getStoredTheme()) {
      return;
    }

    if (typeof window.matchMedia !== "function") {
      return;
    }

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const handleChange = (event: MediaQueryListEvent) => {
      setTheme(event.matches ? "dark" : "light");
    };

    mediaQuery.addEventListener("change", handleChange);

    return () => mediaQuery.removeEventListener("change", handleChange);
  }, []);

  const nextTheme = theme === "dark" ? "light" : "dark";

  return (
    <main className={styles["app-shell"]}>
      <header className={styles["shell-topbar"]}>
        <div className={styles["shell-brand-mark"]}>
          <span className={styles["shell-logo"]} aria-hidden="true">
            <svg viewBox="0 0 28 28" role="presentation">
              <path
                d="M8 3.5h12l6 10.5-6 10.5H8L2 14 8 3.5z"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
              />
              <path
                d="M11 10v8M17 10v8M11 14h6"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
                strokeLinecap="round"
              />
            </svg>
          </span>
          <div>
            <p>Hiveplane</p>
            <span>control plane</span>
          </div>
        </div>

        <div className={styles["shell-session"]}>
          <button
            className={styles["theme-toggle"]}
            type="button"
            aria-label={`Switch to ${nextTheme} mode`}
            aria-pressed={theme === "dark"}
            title={`Switch to ${nextTheme} mode`}
            onClick={() => setTheme(nextTheme)}
          >
            <span className={styles["theme-toggle-icon"]} aria-hidden="true">
              {theme === "dark" ? (
                <svg viewBox="0 0 16 16" role="presentation">
                  <path
                    d="M8 2.25v1.5M8 12.25v1.5M3.76 3.76l1.06 1.06M11.18 11.18l1.06 1.06M2.25 8h1.5M12.25 8h1.5M3.76 12.24l1.06-1.06M11.18 4.82l1.06-1.06M8 11a3 3 0 100-6 3 3 0 000 6z"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                  />
                </svg>
              ) : (
                <svg viewBox="0 0 16 16" role="presentation">
                  <path
                    d="M10.75 2.5a5.75 5.75 0 102.75 10.8A6.5 6.5 0 0110.75 2.5z"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinejoin="round"
                  />
                </svg>
              )}
            </span>
            <span>{theme === "dark" ? "Dark" : "Light"}</span>
          </button>
          <div className={styles["shell-session-copy"]}>
            <span className="workspace-badge">Signed in</span>
            <strong>{session.email}</strong>
            <span className={styles["shell-company-id"]}>
              Company <code>{session.company_id}</code>
            </span>
          </div>
          <button
            className="secondary-button"
            type="button"
            disabled={busy}
            onClick={() => {
              void logout();
            }}
          >
            {busy ? "Signing out..." : "Sign out"}
          </button>
        </div>
      </header>

      <section className={styles["shell-page-heading"]}>
        <p className="state-eyebrow">{pageEyebrow}</p>
        <h1>{pageTitle}</h1>
        <p className="workspace-intro">{pageDescription}</p>
      </section>

      <div className={styles["shell-grid"]}>
        <aside className={styles["shell-nav"]}>
          <nav aria-label="Workspace navigation">
            {workspaceNav.map((item) => {
              const path = item.path;

              if (path !== null) {
                return (
                  <button
                    key={item.label}
                    type="button"
                    className={
                      isCurrentPath(activePath, path)
                        ? `${styles["shell-nav-link"]} ${styles["shell-nav-link-active"]}`
                        : styles["shell-nav-link"]
                    }
                    aria-current={
                      isCurrentPath(activePath, path) ? "page" : undefined
                    }
                    onClick={() => navigate(path)}
                  >
                    <span>{item.label}</span>
                    <small>{item.description}</small>
                  </button>
                );
              }

              return (
                <div
                  key={item.label}
                  className={`${styles["shell-nav-link"]} ${styles["shell-nav-link-disabled"]}`}
                >
                  <span>{item.label}</span>
                  <small>{item.description}</small>
                </div>
              );
            })}
          </nav>
        </aside>

        <section className={styles["shell-content"]}>{children}</section>
      </div>
    </main>
  );
}
