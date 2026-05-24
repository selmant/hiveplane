import { useMemo, useState } from "react";

import { AsyncState } from "../common/AsyncState";
import { AuditEventCard } from "./AuditEventCard";
import { type AuditFilters, useAuditEvents } from "./auditQueries";
import styles from "./AuditPage.module.css";

const pageSize = 20;

const eventTypeOptions = [
  "owner-resource-write",
  "owner-quota-update",
  "owner-decision",
  "owner-session-create",
  "cluster-sync-report",
  "sync-report",
  "runtime.budget_exceeded",
  "runtime.budget_recovered",
  "runtime.task_enforcement",
] as const;

const actorTypeOptions = ["owner", "cluster", "operator", "system"] as const;
const targetKindOptions = ["Agent", "AgentTask"] as const;

export interface AuditPageProps {
  companyId: string;
}

function updateFilter(
  filters: AuditFilters,
  key: "eventType" | "actorType" | "targetKind",
  value: string,
): AuditFilters {
  return {
    ...filters,
    [key]: value,
    limit: pageSize,
  };
}

export function AuditPage({ companyId }: AuditPageProps) {
  const [filters, setFilters] = useState<AuditFilters>({
    limit: pageSize,
    eventType: "",
    actorType: "",
    targetKind: "",
  });

  const auditQuery = useAuditEvents(companyId, filters);
  const visibleCount = auditQuery.data?.items.length ?? 0;
  const canLoadMore = visibleCount >= filters.limit;
  const activeFilterCount = useMemo(
    () =>
      [filters.eventType, filters.actorType, filters.targetKind].filter(
        (value) => value.length > 0,
      ).length,
    [filters.actorType, filters.eventType, filters.targetKind],
  );

  return (
    <section className={styles["audit-page"]}>
      <div className={`workspace-card ${styles["audit-hero"]}`}>
        <p className="state-eyebrow">Audit</p>
        <h2>Trace workspace writes and runtime events without JSON noise.</h2>
        <p className="card-copy">
          The audit stream opens as a compact compliance ledger. Expand a row
          only when you need the recorded payload.
        </p>
      </div>

      <section
        className={`workspace-card ${styles["audit-filter-card"]}`}
        aria-label="Audit filters"
      >
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Filters</p>
            <h3>Query the stream inline.</h3>
          </div>
          <span className="state-pill state-pill-neutral">
            {activeFilterCount} active · limit {filters.limit}
          </span>
        </div>

        <div className={styles["audit-filter-grid"]}>
          <label className="field">
            <span>Event type</span>
            <select
              value={filters.eventType}
              onChange={(event) =>
                setFilters((current) =>
                  updateFilter(current, "eventType", event.target.value),
                )
              }
            >
              <option value="">All events</option>
              {eventTypeOptions.map((eventType) => (
                <option key={eventType} value={eventType}>
                  {eventType}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Actor type</span>
            <select
              value={filters.actorType}
              onChange={(event) =>
                setFilters((current) =>
                  updateFilter(current, "actorType", event.target.value),
                )
              }
            >
              <option value="">All actors</option>
              {actorTypeOptions.map((actorType) => (
                <option key={actorType} value={actorType}>
                  {actorType}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Target kind</span>
            <select
              value={filters.targetKind}
              onChange={(event) =>
                setFilters((current) =>
                  updateFilter(current, "targetKind", event.target.value),
                )
              }
            >
              <option value="">All targets</option>
              {targetKindOptions.map((targetKind) => (
                <option key={targetKind} value={targetKind}>
                  {targetKind}
                </option>
              ))}
            </select>
          </label>
        </div>
      </section>

      <AsyncState
        title="Audit events"
        description="Loading hosted audit events."
        loading={auditQuery.isLoading}
        error={
          auditQuery.error instanceof Error ? auditQuery.error.message : null
        }
        empty={!auditQuery.data?.items.length}
        emptyTitle="No audit events found."
        emptyDescription="Relax the filters or wait for owner writes, sync outcomes, and runtime events."
      >
        <div className={styles["audit-event-list"]}>
          {auditQuery.data?.items.map((event) => (
            <AuditEventCard
              key={`${event.eventType}/${event.actorType}/${event.occurredAt}`}
              event={event}
            />
          ))}
        </div>
        <div className={styles["audit-load-more-row"]}>
          <button
            className="secondary-button"
            type="button"
            disabled={!canLoadMore || auditQuery.isFetching}
            onClick={() =>
              setFilters((current) => ({
                ...current,
                limit: current.limit + pageSize,
              }))
            }
          >
            {canLoadMore ? "Load more" : "No more events"}
          </button>
        </div>
      </AsyncState>
    </section>
  );
}
