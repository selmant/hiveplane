import { useState, type FormEvent } from "react";

import type { LoginCredentials } from "../lib/session";
import styles from "./login.module.css";

export interface LoginRouteProps {
  onSignIn: (credentials: LoginCredentials) => Promise<void>;
  loading?: boolean;
  error?: string | null;
}

export function LoginRoute({
  onSignIn,
  loading = false,
  error = null,
}: LoginRouteProps) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [fieldError, setFieldError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldError(null);

    const normalizedEmail = email.trim().toLowerCase();
    if (normalizedEmail.length === 0 || !normalizedEmail.includes("@")) {
      setFieldError("Enter a valid email address.");
      return;
    }

    if (password.trim().length === 0) {
      setFieldError("Enter your password.");
      return;
    }

    void onSignIn({
      email: normalizedEmail,
      password,
    });
  }

  return (
    <main className={styles["auth-shell"]}>
      <section className={styles["auth-hero"]}>
        <div className={styles["auth-brand"]}>
          <span className={styles["auth-logo"]} aria-hidden="true">
            H
          </span>
          <span>Hiveplane</span>
        </div>

        <div className={styles["auth-copy"]}>
          <p className="workspace-kicker">Hiveplane workspace</p>
          <h1>Sign in to your company control plane.</h1>
          <p className={styles["auth-intro"]}>
            Run hosted cluster operations from one focused surface, with
            resource state, audit, history, and approval gates waiting behind
            the owner session.
          </p>
        </div>

        <div className={styles["auth-visual"]} aria-hidden="true">
          <span />
          <span />
          <span />
        </div>
      </section>

      <section className={styles["auth-card"]} aria-label="Owner sign in">
        <form className={styles["auth-form"]} onSubmit={handleSubmit}>
          <label className="field">
            <span>Email</span>
            <input
              autoComplete="email"
              disabled={loading}
              name="email"
              type="email"
              value={email}
              onChange={(event) => setEmail(event.target.value)}
            />
          </label>

          <label className="field">
            <span>Password</span>
            <input
              autoComplete="current-password"
              disabled={loading}
              name="password"
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </label>

          {(fieldError ?? error) && (
            <p className="form-error" role="alert">
              {fieldError ?? error}
            </p>
          )}

          <button className="primary-button" type="submit" disabled={loading}>
            {loading ? "Signing in..." : "Sign in"}
          </button>
        </form>
      </section>
    </main>
  );
}
