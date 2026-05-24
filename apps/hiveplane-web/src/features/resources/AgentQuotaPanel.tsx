import { useState } from "react";

import type { ApiError } from "../../lib/api";
import { QuotaEditorForm } from "../quotas/QuotaEditorForm";
import { useUpdateQuotaMutation } from "../quotas/quotaMutations";
import {
  useAgentQuota,
  type BudgetConfig,
  type AgentQuotaRuntimeState,
} from "../quotas/quotaQueries";
import styles from "./SupportPanels.module.css";

interface AgentQuotaPanelProps {
  companyId: string;
  namespace: string;
  name: string;
}

function formatCurrency(value: number | null | undefined): string {
  if (value === null || value === undefined) return "—";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
  }).format(value);
}

function formatTokens(value: number | null | undefined): string {
  if (value === null || value === undefined) return "—";
  return new Intl.NumberFormat("en-US").format(value);
}

function parseBudgetCost(
  value: string | number | null | undefined,
): number | null {
  if (value === null || value === undefined || value === "") return null;
  if (typeof value === "number")
    return Number.isFinite(value) && value > 0 ? value : null;
  const parsed = Number.parseFloat(value.replace(/[^0-9.]/g, ""));
  return Number.isFinite(parsed) ? parsed : null;
}

function budgetPercent(
  runtime: AgentQuotaRuntimeState | null | undefined,
  budget: BudgetConfig | null | undefined,
): number | null {
  const maxCost = parseBudgetCost(budget?.maxCostPerDay);
  if (!runtime || !maxCost || maxCost <= 0) return null;
  return Math.round((runtime.currentCostUsd / maxCost) * 100);
}

function meterToneClass(percent: number | null): string {
  if (percent === null) return "budget-meter";
  const clamped = Math.min(100, percent);
  if (clamped >= 90) return "budget-meter budget-meter-high";
  if (clamped >= 70) return "budget-meter budget-meter-mid";
  return "budget-meter budget-meter-low";
}

function budgetStatusLabel(status: string | null | undefined): string {
  if (!status) return "Unknown";
  const labels: Record<string, string> = {
    ok: "Within budget",
    warn: "Approaching limit",
    exceeded: "Over budget",
    throttled: "Throttled",
  };
  return labels[status] ?? status;
}

function budgetStatusTone(status: string | null | undefined): string {
  if (!status) return "state-pill state-pill-neutral";
  const tones: Record<string, string> = {
    ok: "state-pill state-pill-positive",
    warn: "state-pill state-pill-warning",
    exceeded: "state-pill state-pill-warning",
    throttled: "state-pill state-pill-warning",
  };
  return tones[status] ?? "state-pill state-pill-neutral";
}

export function AgentQuotaPanel({
  companyId,
  namespace,
  name,
}: AgentQuotaPanelProps) {
  const [editing, setEditing] = useState(false);
  const [successMessage, setSuccessMessage] = useState<string | null>(null);
  const quotaQuery = useAgentQuota(companyId, namespace || null, name || null);
  const quotaMutation = useUpdateQuotaMutation(companyId, namespace, name);
  const quota = quotaQuery.data;
  const runtime = quota?.runtime;
  const rawPercent = budgetPercent(runtime, quota?.budget);
  const displayPercent =
    rawPercent !== null ? Math.min(100, Math.max(0, rawPercent)) : null;
  const isOverBudget = rawPercent !== null && rawPercent >= 100;
  const canLoad = namespace.trim().length > 0 && name.trim().length > 0;

  const quotaLimit = parseBudgetCost(quota?.budget?.maxCostPerDay);
  const currentCost = runtime?.currentCostUsd ?? null;
  const budgetRemaining =
    quotaLimit !== null && currentCost !== null
      ? Math.max(0, quotaLimit - currentCost)
      : null;

  async function handleSubmitBudget(budget: BudgetConfig | null) {
    setSuccessMessage(null);
    const result = await quotaMutation.mutateAsync({ budget });
    setSuccessMessage(
      `Saved budget for ${result.agent.namespace}/${result.agent.agentName}.`,
    );
  }

  return (
    <section className={styles["inline-panel"]}>
      <div className={styles["inline-panel-heading"]}>
        <div>
          <p className="state-eyebrow">Quota</p>
          <h3>Budget and runtime usage</h3>
        </div>
        <button
          className="secondary-button"
          type="button"
          disabled={!canLoad}
          onClick={() => setEditing((current) => !current)}
        >
          {editing ? "Close" : "Edit quota"}
        </button>
      </div>

      {!canLoad ? (
        <p className="card-copy">
          Save the Agent namespace and name before quota state can load.
        </p>
      ) : quotaQuery.isLoading ? (
        <p className="card-copy">Loading quota state…</p>
      ) : quotaQuery.error instanceof Error ? (
        <p className="form-error">{quotaQuery.error.message}</p>
      ) : (
        <>
          <div className={styles["inline-stat-grid"]}>
            <div>
              <span>Runtime cost</span>
              <strong>{formatCurrency(runtime?.currentCostUsd)}</strong>
            </div>
            <div>
              <span>Max cost/day</span>
              <strong>
                {quotaLimit !== null ? formatCurrency(quotaLimit) : "—"}
              </strong>
            </div>
            <div>
              <span>Tokens used</span>
              <strong>{formatTokens(runtime?.currentTokens)}</strong>
            </div>
            <div>
              <span>Revision</span>
              <strong>{quota?.desiredRevision ?? "—"}</strong>
            </div>
          </div>

          <div
            className={styles["inline-panel-heading"]}
            style={{ flexWrap: "nowrap" }}
          >
            <span className="card-copy">Budget status</span>
            <span className={budgetStatusTone(runtime?.budgetStatus)}>
              {budgetStatusLabel(runtime?.budgetStatus)}
            </span>
          </div>

          <div className={meterToneClass(displayPercent)} aria-hidden="true">
            <span
              className="budget-meter-fill"
              style={{ width: `${displayPercent ?? 0}%` }}
            />
          </div>

          <p className="card-copy">
            {isOverBudget ? (
              <span className="state-pill state-pill-warning">
                Budget exceeded
              </span>
            ) : budgetRemaining !== null ? (
              `${formatCurrency(budgetRemaining)} remaining today.`
            ) : displayPercent !== null ? (
              `${displayPercent}% of daily budget used.`
            ) : (
              "Set a daily cost budget to enable the usage meter."
            )}
          </p>

          {runtime?.enforcementAction ? (
            <p className="card-copy">
              Enforcement: {runtime.enforcementAction}
              {runtime.enforcementReason
                ? ` — ${runtime.enforcementReason}`
                : ""}
            </p>
          ) : null}
        </>
      )}

      {editing && quota ? (
        <QuotaEditorForm
          key={`${namespace}/${name}:${quota.desiredRevision}`}
          initialBudget={quota.budget}
          loading={quotaMutation.isPending}
          mutationError={quotaMutation.error as ApiError | Error | null}
          successMessage={successMessage}
          onSubmit={handleSubmitBudget}
        />
      ) : null}
    </section>
  );
}
