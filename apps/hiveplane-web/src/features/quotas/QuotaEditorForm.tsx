import { useState, type FormEvent } from "react";

import type { ApiError } from "../../lib/api";
import { readRecord, trimList } from "../../lib/parse";
import type { BudgetConfig, BudgetAction } from "./quotaQueries";
import styles from "./QuotaPage.module.css";

export interface QuotaEditorFormProps {
  initialBudget: BudgetConfig | null;
  loading?: boolean;
  mutationError?: ApiError | Error | null;
  successMessage?: string | null;
  onSubmit: (budget: BudgetConfig | null) => Promise<void>;
}

interface DraftBudget {
  maxTokensPerHour: string;
  maxCostPerDay: string;
  action: BudgetAction | "";
  allowedModels: string;
}

function budgetToDraft(budget: BudgetConfig | null): DraftBudget {
  return {
    maxTokensPerHour:
      budget?.maxTokensPerHour !== null &&
      budget?.maxTokensPerHour !== undefined
        ? String(budget.maxTokensPerHour)
        : "",
    maxCostPerDay:
      budget?.maxCostPerDay !== null && budget?.maxCostPerDay !== undefined
        ? String(budget.maxCostPerDay)
        : "",
    action: budget?.action ?? "",
    allowedModels: budget?.allowedModels?.join(", ") ?? "",
  };
}

function draftToBudget(draft: DraftBudget): BudgetConfig | null {
  const maxTokensText = draft.maxTokensPerHour.trim();
  const maxCostText = draft.maxCostPerDay.trim();
  const allowedModels = trimList(draft.allowedModels);

  if (
    maxTokensText.length === 0 &&
    maxCostText.length === 0 &&
    draft.action === "" &&
    allowedModels === null
  ) {
    return null;
  }

  const parsedMaxTokensPerHour =
    maxTokensText.length === 0 ? null : Number.parseInt(maxTokensText, 10);
  if (
    maxTokensText.length > 0 &&
    (parsedMaxTokensPerHour === null ||
      Number.isNaN(parsedMaxTokensPerHour) ||
      parsedMaxTokensPerHour < 0)
  ) {
    throw new Error(
      "Max tokens per hour must be a whole number greater than or equal to 0.",
    );
  }

  return {
    maxTokensPerHour: parsedMaxTokensPerHour,
    maxCostPerDay: maxCostText.length > 0 ? maxCostText : null,
    action: draft.action === "" ? null : draft.action,
    allowedModels,
  };
}

function renderValidationDetails(details: unknown): string[] {
  if (!Array.isArray(details)) {
    return [];
  }

  return details
    .map((detail) => {
      if (!detail || typeof detail !== "object") {
        return null;
      }

      const record = detail as Record<string, unknown>;
      const field = typeof record.field === "string" ? record.field : "budget";
      const message =
        typeof record.message === "string" ? record.message : "Invalid value";

      return `${field}: ${message}`;
    })
    .filter((item): item is string => item !== null);
}

function readValidationDetails(error: ApiError | Error | null): string[] {
  if (!(error instanceof Error) || !("details" in error)) {
    return [];
  }

  const payload = readRecord(error.details);
  return renderValidationDetails(payload.details ?? payload.validation_errors);
}

export function QuotaEditorForm({
  initialBudget,
  loading = false,
  mutationError = null,
  successMessage = null,
  onSubmit,
}: QuotaEditorFormProps) {
  const [draft, setDraft] = useState<DraftBudget>(() =>
    budgetToDraft(initialBudget),
  );
  const [fieldError, setFieldError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldError(null);

    try {
      const budget = draftToBudget(draft);
      void onSubmit(budget).catch((error: unknown) => {
        setFieldError(
          error instanceof Error ? error.message : "Unable to update quota.",
        );
      });
    } catch (error) {
      setFieldError(
        error instanceof Error ? error.message : "Unable to update quota.",
      );
    }
  }

  const validationDetails = readValidationDetails(mutationError);

  return (
    <form
      className={`workspace-card ${styles["quota-form"]}`}
      onSubmit={handleSubmit}
    >
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Budget editor</p>
          <h3>Update the hosted Agent budget.</h3>
        </div>
        <span className="tag">Hosted API</span>
      </div>

      <div className={styles["quota-form-grid"]}>
        <label className="field">
          <span>Max tokens per hour</span>
          <input
            disabled={loading}
            inputMode="numeric"
            name="maxTokensPerHour"
            placeholder="e.g. 12000"
            type="number"
            min="0"
            step="1"
            value={draft.maxTokensPerHour}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                maxTokensPerHour: event.target.value,
              }))
            }
          />
        </label>

        <label className="field">
          <span>Max cost per day</span>
          <input
            disabled={loading}
            name="maxCostPerDay"
            placeholder="e.g. $100"
            type="text"
            value={draft.maxCostPerDay}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                maxCostPerDay: event.target.value,
              }))
            }
          />
        </label>

        <label className="field">
          <span>Budget action</span>
          <select
            disabled={loading}
            name="action"
            value={draft.action}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                action: event.target.value as BudgetAction | "",
              }))
            }
          >
            <option value="">Unset</option>
            <option value="pause">Pause</option>
            <option value="alert">Alert</option>
            <option value="throttle">Throttle</option>
          </select>
        </label>

        <label className={`field ${styles["quota-form-span"]}`}>
          <span>Allowed models</span>
          <textarea
            disabled={loading}
            name="allowedModels"
            placeholder="gpt-5, gpt-4.1"
            rows={4}
            value={draft.allowedModels}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                allowedModels: event.target.value,
              }))
            }
          />
        </label>
      </div>

      <div className={styles["quota-form-actions"]}>
        <button className="primary-button" type="submit" disabled={loading}>
          {loading ? "Saving..." : "Save budget"}
        </button>
        <p className={styles["quota-form-hint"]}>
          Leave every field blank to clear the stored budget settings.
        </p>
      </div>

      {(fieldError || mutationError || successMessage) && (
        <div className={styles["quota-form-feedback"]} aria-live="polite">
          {fieldError ? <p className="form-error">{fieldError}</p> : null}
          {mutationError ? (
            <div className="form-error">
              <p>{mutationError.message}</p>
              {validationDetails.length > 0 ? (
                <ul className="form-error-list">
                  {validationDetails.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : null}
          {successMessage ? (
            <p className="form-success">{successMessage}</p>
          ) : null}
        </div>
      )}
    </form>
  );
}
