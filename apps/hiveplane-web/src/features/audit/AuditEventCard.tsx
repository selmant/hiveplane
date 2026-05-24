import { useMemo, useState } from "react";

import { formatTime } from "../../lib/formatTime";
import type { AuditEvent } from "./auditQueries";
import styles from "./AuditPage.module.css";

function fullTimestamp(value: string): string {
  return formatTime(value);
}

function relativeTimestamp(value: string): string {
  const timestamp = new Date(value).getTime();
  if (!Number.isFinite(timestamp)) {
    return "Unknown time";
  }

  const elapsedSeconds = Math.round((timestamp - Date.now()) / 1000);
  const formatter = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  const divisions = [
    { amount: 60, unit: "second" },
    { amount: 60, unit: "minute" },
    { amount: 24, unit: "hour" },
    { amount: 7, unit: "day" },
    { amount: 4.34524, unit: "week" },
    { amount: 12, unit: "month" },
    { amount: Number.POSITIVE_INFINITY, unit: "year" },
  ] as const;

  let duration = elapsedSeconds;
  for (const division of divisions) {
    if (Math.abs(duration) < division.amount) {
      return formatter.format(
        Math.round(duration),
        division.unit as Intl.RelativeTimeFormatUnit,
      );
    }
    duration /= division.amount;
  }

  return fullTimestamp(value);
}

function targetLabel(event: AuditEvent): string {
  return [event.target.kind, event.target.namespace, event.target.name]
    .filter((item): item is string => Boolean(item))
    .join(" / ");
}

function actorLabel(event: AuditEvent): string {
  return event.actorId
    ? `${event.actorType} / ${event.actorId}`
    : event.actorType;
}

function relatedDecisionId(event: AuditEvent): string | null {
  const value = event.payload.approvalDecisionId ?? event.payload.decisionId;
  return typeof value === "string" && value.length > 0 ? value : null;
}

export function AuditEventCard({ event }: { event: AuditEvent }) {
  const [expanded, setExpanded] = useState(false);
  const hasPayloadFields = Object.keys(event.payload).length > 0;
  const payloadJson = useMemo(
    () =>
      hasPayloadFields
        ? JSON.stringify(event.payload, null, 2)
        : "No payload fields recorded.",
    [event.payload, hasPayloadFields],
  );
  const timestampLabel = relativeTimestamp(event.occurredAt);
  const timestampTitle = fullTimestamp(event.occurredAt);
  const decisionId = relatedDecisionId(event);

  return (
    <article className={`workspace-card ${styles["audit-event-card"]}`}>
      <button
        className={styles["audit-event-toggle"]}
        type="button"
        aria-expanded={expanded}
        onClick={() => setExpanded((current) => !current)}
      >
        <span className={styles["audit-event-primary"]}>
          <span className="state-eyebrow">{event.eventType}</span>
          <strong>{targetLabel(event)}</strong>
        </span>
        <span className={styles["audit-event-meta"]}>
          <span>{actorLabel(event)}</span>
          {decisionId ? <span>{decisionId}</span> : null}
          <span className="state-pill state-pill-neutral">{event.outcome}</span>
          <time dateTime={event.occurredAt} title={timestampTitle}>
            {timestampLabel}
          </time>
        </span>
      </button>

      {expanded ? (
        <pre className={styles["audit-payload"]}>{payloadJson}</pre>
      ) : null}
    </article>
  );
}
