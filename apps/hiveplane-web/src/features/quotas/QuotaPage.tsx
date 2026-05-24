import { useEffect, useMemo, useState } from "react";
import { useLocation } from "wouter";

import type { ApiError } from "../../lib/api";
import { workspaceRoutes } from "../../lib/routes";
import styles from "./QuotaPage.module.css";
import { AsyncState } from "../common/AsyncState";
import {
  resourceIdentityKey,
  resourceKinds,
  type DesiredResourceResponse,
  useResourceCollections,
} from "../resources/resourceQueries";
import { useAgentQuota, useCompanyQuota } from "./quotaQueries";
import {
  useUpdateCompanyQuotaMutation,
  useUpdateQuotaMutation,
} from "./quotaMutations";
import { QuotaEditorForm } from "./QuotaEditorForm";

interface SelectedAgentState {
  namespace: string;
  name: string;
}

function readInitialAgent(): SelectedAgentState | null {
  const params = new URLSearchParams(window.location.search);
  const namespace = params.get("namespace")?.trim() ?? "";
  const name = params.get("name")?.trim() ?? "";

  if (namespace.length === 0 || name.length === 0) {
    return null;
  }

  return { namespace, name };
}

function formatTime(value: string | null | undefined): string {
  if (!value) return "—";
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function formatCurrency(value: number | null | undefined): string {
  if (value === null || value === undefined) return "—";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
  }).format(value);
}

function parseCurrencyLimit(
  value: string | number | null | undefined,
): number | null {
  if (value === null || value === undefined || value === "") return null;
  if (typeof value === "number")
    return Number.isFinite(value) && value > 0 ? value : null;
  const normalized = value.replace(/[^0-9.-]/g, "");
  if (normalized.length === 0) return null;
  const parsed = Number.parseFloat(normalized);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

function formatTokens(value: number | null | undefined): string {
  if (value === null || value === undefined) return "—";
  return new Intl.NumberFormat("en-US").format(value);
}

function syncStateLabel(resource: DesiredResourceResponse): string {
  if (resource.deleted_at) return "Deleted";
  switch (resource.sync_state) {
    case "applied":
      return "Applied";
    case "pending":
      return "Pending";
    case "failed":
      return "Failed";
    default:
      return resource.sync_state;
  }
}

function syncStateTone(resource: DesiredResourceResponse): string {
  if (resource.deleted_at) return "state-pill state-pill-neutral";
  if (resource.sync_state === "failed") return "state-pill state-pill-warning";
  if (resource.sync_state === "applied")
    return "state-pill state-pill-positive";
  return "state-pill state-pill-neutral";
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

function meterToneClass(percent: number | null): string {
  if (percent === null) return `budget-meter ${styles["budget-meter-track"]}`;
  if (percent >= 90)
    return `budget-meter budget-meter-high ${styles["budget-meter-track"]}`;
  if (percent >= 70)
    return `budget-meter budget-meter-mid ${styles["budget-meter-track"]}`;
  return `budget-meter budget-meter-low ${styles["budget-meter-track"]}`;
}

export interface QuotaPageProps {
  companyId: string;
}

export function QuotaPage({ companyId }: QuotaPageProps) {
  const [, navigate] = useLocation();
  const [selectedAgent, setSelectedAgent] = useState<SelectedAgentState | null>(
    () => readInitialAgent(),
  );
  const [agentSearch, setAgentSearch] = useState("");
  const [successMessage, setSuccessMessage] = useState<string | null>(null);
  const resourceQueries = useResourceCollections(companyId);
  const companyQuotaQuery = useCompanyQuota(companyId);
  const agentKindIndex = resourceKinds.findIndex((k) => k.kind === "Agent");
  const agentQuery = resourceQueries[agentKindIndex];
  const agents = useMemo(
    () =>
      [...(agentQuery?.data?.items ?? [])].sort((a, b) =>
        resourceIdentityKey(a).localeCompare(resourceIdentityKey(b)),
      ),
    [agentQuery?.data?.items],
  );

  const quotaQuery = useAgentQuota(
    companyId,
    selectedAgent?.namespace ?? null,
    selectedAgent?.name ?? null,
  );
  const quotaMutation = useUpdateQuotaMutation(
    companyId,
    selectedAgent?.namespace ?? "",
    selectedAgent?.name ?? "",
  );
  const companyQuotaMutation = useUpdateCompanyQuotaMutation(companyId);

  useEffect(() => {
    if (!selectedAgent) return;
    const params = new URLSearchParams();
    params.set("namespace", selectedAgent.namespace);
    params.set("name", selectedAgent.name);
    navigate(`${workspaceRoutes.quotas}?${params.toString()}`, {
      replace: true,
    });
  }, [navigate, selectedAgent]);

  async function handleSubmitBudget(
    budget: Parameters<typeof quotaMutation.mutateAsync>[0]["budget"],
  ) {
    if (!selectedAgent) {
      throw new Error("Choose an Agent before saving budget settings.");
    }
    setSuccessMessage(null);
    const result = await quotaMutation.mutateAsync({ budget });
    setSuccessMessage(
      `Saved budget for ${result.agent.namespace}/${result.agent.agentName} at revision ${result.desiredRevision}.`,
    );
  }

  async function handleSubmitCompanyBudget(
    budget: Parameters<typeof companyQuotaMutation.mutateAsync>[0]["budget"],
  ) {
    setSuccessMessage(null);
    const result = await companyQuotaMutation.mutateAsync({ budget });
    setSuccessMessage(`Saved company shared quota for ${result.companyId}.`);
  }

  function handleSelectAgent(agent: DesiredResourceResponse) {
    setSelectedAgent({ namespace: agent.namespace, name: agent.name });
    setSuccessMessage(null);
  }

  const runtime = quotaQuery.data?.runtime;
  const loadedAgent = quotaQuery.data?.agent;
  const isAgentLoaded = Boolean(
    selectedAgent?.namespace && selectedAgent?.name,
  );
  const selectedAgentKey = selectedAgent
    ? `${selectedAgent.namespace}/${selectedAgent.name}`
    : null;
  const selectedAgentResource =
    agents.find((a) => resourceIdentityKey(a) === selectedAgentKey) ?? null;
  const selectedAgentLabel = selectedAgent
    ? `${selectedAgent.namespace}/${selectedAgent.name}`
    : "No Agent selected";
  const searchNeedle = agentSearch.trim().toLowerCase();
  const filteredAgents = useMemo(
    () =>
      searchNeedle.length === 0
        ? agents
        : agents.filter((agent) => {
            const identity = resourceIdentityKey(agent).toLowerCase();
            return (
              identity.includes(searchNeedle) ||
              agent.sync_state.toLowerCase().includes(searchNeedle)
            );
          }),
    [agents, searchNeedle],
  );

  const quotaLimit = parseCurrencyLimit(quotaQuery.data?.budget?.maxCostPerDay);
  const currentCost = runtime?.currentCostUsd ?? null;
  const rawPercent =
    quotaLimit !== null && currentCost !== null
      ? (currentCost / quotaLimit) * 100
      : null;
  const budgetPercentage =
    rawPercent !== null ? Math.min(100, Math.max(0, rawPercent)) : null;
  const isOverBudget = rawPercent !== null && rawPercent >= 100;
  const budgetRemaining =
    quotaLimit !== null && currentCost !== null
      ? Math.max(0, quotaLimit - currentCost)
      : null;
  const quotaFormKey = quotaQuery.data
    ? `${quotaQuery.data.agent.namespace}/${quotaQuery.data.agent.agentName}:${quotaQuery.data.desiredRevision}`
    : selectedAgent
      ? `${selectedAgent.namespace}/${selectedAgent.name}:empty`
      : "quota-unselected";

  return (
    <section className={styles["quota-page"]}>
      <div className={`workspace-card ${styles["quota-hero"]}`}>
        <p className="state-eyebrow">Quota management</p>
        <h2>Agent budget control desk.</h2>
        <p className="card-copy">
          Pick an Agent from desired state, inspect live quota telemetry, and
          adjust the hosted budget without typing resource coordinates.
        </p>
      </div>

      <div className={`workspace-card ${styles["quota-runtime-card"]}`}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Company shared quota</p>
            <h3>All agents spend down this budget together.</h3>
          </div>
          <span
            className={budgetStatusTone(
              companyQuotaQuery.data?.runtime.budgetStatus,
            )}
          >
            {budgetStatusLabel(companyQuotaQuery.data?.runtime.budgetStatus)}
          </span>
        </div>
        <div className={styles["quota-runtime-grid"]}>
          <div className={styles["metric-card"]}>
            <span>Current tokens</span>
            <strong>
              {formatTokens(companyQuotaQuery.data?.runtime.currentTokens)}
            </strong>
          </div>
          <div className={styles["metric-card"]}>
            <span>Current cost</span>
            <strong>
              {formatCurrency(companyQuotaQuery.data?.runtime.currentCostUsd)}
            </strong>
          </div>
          <div className={styles["metric-card"]}>
            <span>Paused agents</span>
            <strong>{companyQuotaQuery.data?.runtime.pausedAgents ?? 0}</strong>
          </div>
        </div>
        <QuotaEditorForm
          initialBudget={companyQuotaQuery.data?.budget ?? null}
          loading={
            companyQuotaQuery.isLoading || companyQuotaMutation.isPending
          }
          onSubmit={handleSubmitCompanyBudget}
        />
      </div>

      <div className={styles["quota-selector-grid"]}>
        <div className={`workspace-card ${styles["quota-selector"]}`}>
          <div className="card-heading">
            <div>
              <p className="state-eyebrow">Agent picker</p>
              <h3>
                {agents.length} Agent{agents.length === 1 ? "" : "s"} available
              </h3>
            </div>
            <span className="state-pill state-pill-neutral">
              {selectedAgentLabel}
            </span>
          </div>

          <label className="field">
            <span>Search Agents</span>
            <input
              name="agentSearch"
              value={agentSearch}
              onChange={(event) => setAgentSearch(event.target.value)}
              placeholder="Filter by namespace, name, or sync state"
            />
          </label>

          <AsyncState
            title="Agents"
            description="Loading managed Agents from desired state."
            loading={agentQuery?.isLoading ?? false}
            error={
              agentQuery?.error instanceof Error
                ? agentQuery.error.message
                : null
            }
            empty={agents.length === 0 && !(agentQuery?.isLoading ?? false)}
            emptyTitle="No Agents found."
            emptyDescription="Create an Agent resource first, then return here to edit its quota."
          >
            <div className={styles["agent-list"]} role="listbox">
              {filteredAgents.length > 0 ? (
                filteredAgents.map((agent) => {
                  const identity = resourceIdentityKey(agent);
                  const active = identity === selectedAgentKey;

                  return (
                    <button
                      key={identity}
                      type="button"
                      className={[
                        styles["agent-option"],
                        active ? styles["agent-option-active"] : undefined,
                      ]
                        .filter(Boolean)
                        .join(" ")}
                      aria-selected={active}
                      role="option"
                      onClick={() => handleSelectAgent(agent)}
                    >
                      <span>
                        <strong>{agent.namespace}</strong>
                        <small>{agent.name}</small>
                      </span>
                      <span className={syncStateTone(agent)}>
                        {syncStateLabel(agent)}
                      </span>
                    </button>
                  );
                })
              ) : (
                <p className={styles["quota-form-hint"]}>
                  No Agents match this search.
                </p>
              )}
            </div>
          </AsyncState>

          {selectedAgent && !selectedAgentResource ? (
            <div className={styles["external-selection"]}>
              <p className="state-eyebrow">URL selection</p>
              <strong>{selectedAgentLabel}</strong>
              <span>
                This Agent is not in the loaded resource list, but quota loading
                still uses the namespace and name from the URL.
              </span>
            </div>
          ) : null}
        </div>

        <div className={`workspace-card ${styles["quota-summary"]}`}>
          <div className="card-heading">
            <div>
              <p className="state-eyebrow">Current selection</p>
              <h3>{selectedAgentLabel}</h3>
            </div>
            {selectedAgentResource ? (
              <span className={syncStateTone(selectedAgentResource)}>
                {syncStateLabel(selectedAgentResource)}
              </span>
            ) : (
              <span className="state-pill state-pill-neutral">Quota route</span>
            )}
          </div>

          <p className="card-copy">
            {loadedAgent
              ? `Desired revision ${quotaQuery.data?.desiredRevision} from the hosted quota route.`
              : "The hosted quota route will load runtime state for the chosen agent."}
          </p>
          <div className={styles["quota-summary-grid"]}>
            <div className={styles["quota-stat"]}>
              <span>Runtime tokens</span>
              <strong>{formatTokens(runtime?.currentTokens ?? null)}</strong>
            </div>
            <div className={styles["quota-stat"]}>
              <span>Runtime cost</span>
              <strong>{formatCurrency(runtime?.currentCostUsd ?? null)}</strong>
            </div>
            <div className={styles["quota-stat"]}>
              <span>Budget status</span>
              <strong>
                <span className={budgetStatusTone(runtime?.budgetStatus)}>
                  {budgetStatusLabel(runtime?.budgetStatus)}
                </span>
              </strong>
            </div>
            <div className={styles["quota-stat"]}>
              <span>Captured</span>
              <strong>{formatTime(runtime?.capturedAt ?? null)}</strong>
            </div>
          </div>

          <div className={styles["budget-meter-card"]}>
            <div className={styles["budget-meter-header"]}>
              <span>Daily cost budget</span>
              <strong>
                {quotaLimit !== null && currentCost !== null
                  ? `${formatCurrency(currentCost)} / ${formatCurrency(quotaLimit)}`
                  : quotaQuery.data?.budget?.maxCostPerDay
                    ? `Limit ${quotaQuery.data.budget.maxCostPerDay}`
                    : "No daily cost limit"}
              </strong>
            </div>
            <div
              className={meterToneClass(budgetPercentage)}
              aria-label="Daily cost budget usage"
              role="meter"
              aria-valuemin={0}
              aria-valuemax={quotaLimit ?? undefined}
              aria-valuenow={currentCost ?? undefined}
            >
              <span
                className={`budget-meter-fill ${styles["budget-meter-fill"]}`}
                style={{ width: `${budgetPercentage ?? 0}%` }}
              />
            </div>
            <p className={styles["quota-form-hint"]}>
              {isOverBudget ? (
                <span className={styles["over-budget-note"]}>
                  <span className="state-pill state-pill-warning">
                    Budget exceeded
                  </span>
                  {budgetRemaining !== null ? null : " — no spend remaining."}
                </span>
              ) : budgetRemaining !== null ? (
                `${formatCurrency(budgetRemaining)} remaining today.`
              ) : quotaLimit !== null ? (
                "Waiting for runtime cost telemetry."
              ) : (
                "Set max cost per day below to activate the budget meter."
              )}
            </p>
          </div>
        </div>
      </div>

      <AsyncState
        title="Hosted quota state"
        description="Loading the current Agent quota view."
        loading={quotaQuery.isLoading}
        error={
          quotaQuery.error instanceof Error ? quotaQuery.error.message : null
        }
        empty={!isAgentLoaded}
        emptyTitle="Choose an Agent to load its quota."
        emptyDescription="The workspace needs a namespace and agent name before the hosted API can return runtime quota state."
      >
        {quotaQuery.data ? (
          <div className={styles["quota-detail-grid"]}>
            <article
              className={`workspace-card ${styles["quota-detail-card"]}`}
            >
              <p className="state-eyebrow">Desired state</p>
              <h3>{quotaQuery.data.desiredRevision}</h3>
              <p className="card-copy">
                Revision-backed quota state for{" "}
                {quotaQuery.data.agent.namespace}/
                {quotaQuery.data.agent.agentName}.
              </p>
              <p className="card-copy">
                Budget is stored and validated by the hosted API.
              </p>
            </article>

            <article
              className={`workspace-card ${styles["quota-detail-card"]}`}
            >
              <p className="state-eyebrow">Runtime state</p>
              <h3>
                <span className={budgetStatusTone(runtime?.budgetStatus)}>
                  {budgetStatusLabel(runtime?.budgetStatus)}
                </span>
              </h3>
              <p className="card-copy">
                Source {runtime?.sourceKind ?? "—"}
                {runtime?.sourceRef ? ` · ${runtime.sourceRef}` : ""}
              </p>
              <p className="card-copy">
                Enforcement {runtime?.enforcementAction ?? "none"}.
                {runtime?.enforcementReason
                  ? ` ${runtime.enforcementReason}`
                  : ""}
              </p>
            </article>

            <QuotaEditorForm
              key={quotaFormKey}
              initialBudget={quotaQuery.data.budget}
              loading={quotaMutation.isPending}
              mutationError={quotaMutation.error as ApiError | Error | null}
              successMessage={successMessage}
              onSubmit={handleSubmitBudget}
            />
          </div>
        ) : null}
      </AsyncState>
    </section>
  );
}
