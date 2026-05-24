import type { ReactNode } from "react";

export interface AsyncStateProps {
  title: string;
  description?: string;
  loading: boolean;
  error?: string | null;
  empty?: boolean;
  emptyTitle?: string;
  emptyDescription?: string;
  children: ReactNode;
}

export function AsyncState({
  title,
  description,
  loading,
  error = null,
  empty = false,
  emptyTitle,
  emptyDescription,
  children,
}: AsyncStateProps) {
  if (loading) {
    return (
      <section
        className="state-card state-card-loading"
        aria-busy="true"
        aria-live="polite"
        role="status"
      >
        <p className="state-eyebrow">{title}</p>
        <h2>{description ?? "Loading hosted control-plane data."}</h2>
        <p>Waiting on the hosted API.</p>
      </section>
    );
  }

  if (error) {
    return (
      <section className="state-card state-card-error" role="alert">
        <p className="state-eyebrow">{title}</p>
        <h2>{emptyTitle ?? "The workspace could not load this view."}</h2>
        <p>{error}</p>
      </section>
    );
  }

  if (empty) {
    return (
      <section
        className="state-card state-card-empty"
        aria-live="polite"
        role="status"
      >
        <p className="state-eyebrow">{title}</p>
        <h2>{emptyTitle ?? "Nothing to show yet."}</h2>
        <p>
          {emptyDescription ??
            description ??
            "The hosted API returned no rows."}
        </p>
      </section>
    );
  }

  return <>{children}</>;
}
