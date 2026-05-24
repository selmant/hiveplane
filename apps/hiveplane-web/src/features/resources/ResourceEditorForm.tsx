import {
  useMemo,
  useState,
  type Dispatch,
  type FormEvent,
  type ReactNode,
  type SetStateAction,
} from "react";
import styles from "./ResourceEditorForm.module.css";

import type { ApiError } from "../../lib/api";
import {
  readArray,
  readRecord,
  readString,
  splitLineList,
} from "../../lib/parse";
import type {
  DesiredResourceResponse,
  ManagedResourceKindName,
} from "./resourceQueries";
import type { ResourceWritePayload } from "./ResourceMutationHooks";
import { AgentEditor } from "./editors/AgentEditor";
import { AgentTaskEditor } from "./editors/AgentTaskEditor";
import {
  ErrorList,
  type AgentDraft,
  type AgentTaskDraft,
  type AgentRuntimeValue,
  type ResourceDraftState,
  type SandboxLevelValue,
  type ValidationDetail,
} from "./editors/shared";

function readValidationDetails(
  error: ApiError | Error | null,
): ValidationDetail[] {
  if (!(error instanceof Error) || !("details" in error)) {
    return [];
  }

  const details = error.details;
  if (!details || typeof details !== "object") {
    return [];
  }

  const response = details as Record<string, unknown>;
  const validationErrors = response.validation_errors;
  if (!Array.isArray(validationErrors)) {
    return [];
  }

  return validationErrors
    .map((item) => {
      if (!item || typeof item !== "object") {
        return null;
      }

      const record = item as Record<string, unknown>;
      const field = readString(record.field);
      const message = readString(record.message);
      if (field.length === 0 || message.length === 0) {
        return null;
      }

      return { field, message };
    })
    .filter((item): item is ValidationDetail => item !== null);
}

function safeParseJson<T>(value: string, fallback: T, field: string): T {
  const trimmed = value.trim();
  if (trimmed.length === 0) {
    return fallback;
  }

  try {
    return JSON.parse(trimmed) as T;
  } catch {
    throw new Error(`${field} must contain valid JSON.`);
  }
}

function stringifyJson(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

function toMultiline(value: unknown[]): string {
  return value.map((item) => String(item)).join("\n");
}

function readDisplayString(value: unknown): string {
  if (typeof value === "string") {
    return value;
  }

  if (typeof value === "number" || typeof value === "boolean") {
    return String(value);
  }

  return "";
}

function draftContext(initialResource: DesiredResourceResponse | null): {
  namespace: string;
  name: string;
  spec: Record<string, unknown>;
} {
  const namespace = initialResource?.namespace ?? "";
  const name = initialResource?.name ?? "";
  const spec = readRecord(initialResource?.spec);

  return { namespace, name, spec };
}

function toAgentDraft(
  initialResource: DesiredResourceResponse | null,
): AgentDraft {
  const { namespace, name, spec } = draftContext(initialResource);
  const template = readRecord(spec.template);
  const model = readRecord(template.model);
  const resources = readRecord(template.resources);
  const securityContext = readRecord(template.securityContext);

  return {
    kind: "Agent",
    namespace,
    name,
    image: readString(template.image),
    runtime: readString(template.runtime) as AgentRuntimeValue,
    modelProfileRef: readString(model.profileRef),
    modelProvider: readString(model.provider),
    modelName: readString(model.name),
    modelSecretRef: readString(model.secretRef),
    limitsJson: stringifyJson(readRecord(resources.limits)),
    requestsJson: stringifyJson(readRecord(resources.requests)),
    sandboxLevel: readString(securityContext.sandboxLevel) as SandboxLevelValue,
    allowedEndpoints: toMultiline(readArray(securityContext.allowedEndpoints)),
    runtimeClass: readString(securityContext.runtimeClass),
    seccompProfile: readString(securityContext.seccompProfileLocalhostPath),
  };
}

function toAgentTaskDraft(
  initialResource: DesiredResourceResponse | null,
): AgentTaskDraft {
  const { namespace, name, spec } = draftContext(initialResource);
  const input = readRecord(spec.input);
  const approval = readRecord(spec.approval);

  return {
    kind: "AgentTask",
    namespace,
    name,
    agentRef: readString(spec.agentRef),
    prompt: readString(input.prompt),
    configMapRef: readString(input.configMapRef),
    timeout: readString(spec.timeout),
    retries: readDisplayString(spec.retries),
    approvalRequired: approval.required === true,
    approvers: toMultiline(readArray(approval.approvers)),
    approvalTimeout: readString(approval.timeout),
  };
}

function parseInteger(value: string, field: string): number | undefined {
  const trimmed = value.trim();
  if (trimmed.length === 0) {
    return undefined;
  }

  const parsed = Number.parseInt(trimmed, 10);
  if (Number.isNaN(parsed) || String(parsed) !== trimmed) {
    throw new Error(`${field} must be an integer.`);
  }

  return parsed;
}

function buildAgentPayload(draft: AgentDraft): ResourceWritePayload {
  return {
    namespace: draft.namespace.trim(),
    name: draft.name.trim(),
    spec: {
      template: {
        image: draft.image.trim(),
        runtime: draft.runtime || undefined,
        model:
          draft.modelProfileRef.trim().length > 0 ||
          draft.modelProvider.trim().length > 0 ||
          draft.modelName.trim().length > 0
            ? {
                profileRef: draft.modelProfileRef.trim() || undefined,
                provider: draft.modelProvider.trim(),
                name: draft.modelName.trim(),
                secretRef: draft.modelSecretRef.trim() || undefined,
              }
            : undefined,
        resources:
          draft.limitsJson.trim().length > 0 ||
          draft.requestsJson.trim().length > 0
            ? {
                limits: safeParseJson<Record<string, string>>(
                  draft.limitsJson,
                  {},
                  "spec.template.resources.limits",
                ),
                requests: safeParseJson<Record<string, string>>(
                  draft.requestsJson,
                  {},
                  "spec.template.resources.requests",
                ),
              }
            : undefined,
        securityContext:
          draft.sandboxLevel ||
          draft.allowedEndpoints.trim().length > 0 ||
          draft.runtimeClass.trim().length > 0 ||
          draft.seccompProfile.trim().length > 0
            ? {
                sandboxLevel: draft.sandboxLevel || undefined,
                allowedEndpoints: splitLineList(draft.allowedEndpoints),
                runtimeClass: draft.runtimeClass.trim() || undefined,
                seccompProfileLocalhostPath:
                  draft.seccompProfile.trim() || undefined,
              }
            : undefined,
      },
    },
  };
}

function buildAgentTaskPayload(draft: AgentTaskDraft): ResourceWritePayload {
  const approvers = splitLineList(draft.approvers);
  const approvalEnabled =
    draft.approvalRequired ||
    approvers.length > 0 ||
    draft.approvalTimeout.trim().length > 0;

  return {
    namespace: draft.namespace.trim(),
    name: draft.name.trim(),
    spec: {
      agentRef: draft.agentRef.trim(),
      input: {
        prompt: draft.prompt.trim(),
        configMapRef: draft.configMapRef.trim() || undefined,
      },
      timeout: draft.timeout.trim() || undefined,
      retries:
        draft.retries.trim().length > 0
          ? parseInteger(draft.retries, "spec.retries")
          : undefined,
      approval: approvalEnabled
        ? {
            required: draft.approvalRequired,
            approvers,
            timeout: draft.approvalTimeout.trim() || undefined,
          }
        : undefined,
    },
  };
}

type DraftForKind<K extends ManagedResourceKindName> = Extract<
  ResourceDraftState,
  { kind: K }
>;

interface ResourceKindRenderProps<TDraft extends ResourceDraftState> {
  companyId: string;
  draft: TDraft;
  loading: boolean;
  mode: "create" | "edit";
  validationDetails: ValidationDetail[];
  setDraft: Dispatch<SetStateAction<ResourceDraftState>>;
}

interface ResourceKindRegistryEntry<K extends ManagedResourceKindName> {
  toDraft: (initialResource: DesiredResourceResponse | null) => DraftForKind<K>;
  buildPayload: (draft: DraftForKind<K>) => ResourceWritePayload;
  render: (props: ResourceKindRenderProps<DraftForKind<K>>) => ReactNode;
}

type ResourceKindRegistry = {
  [K in ManagedResourceKindName]: ResourceKindRegistryEntry<K>;
};

const resourceKindRegistry: ResourceKindRegistry = {
  Agent: {
    toDraft: toAgentDraft,
    buildPayload: buildAgentPayload,
    render: ({
      companyId,
      draft,
      loading,
      mode,
      validationDetails,
      setDraft,
    }) => (
      <AgentEditor
        companyId={companyId}
        draft={draft}
        loading={loading}
        mode={mode}
        validationDetails={validationDetails}
        setDraft={setDraft}
      />
    ),
  },
  AgentTask: {
    toDraft: toAgentTaskDraft,
    buildPayload: buildAgentTaskPayload,
    render: ({ companyId, draft, loading, setDraft }) => (
      <AgentTaskEditor
        companyId={companyId}
        draft={draft}
        loading={loading}
        setDraft={setDraft}
      />
    ),
  },
};

function resourceKindEntry<K extends ManagedResourceKindName>(
  kind: K,
): ResourceKindRegistryEntry<K> {
  return resourceKindRegistry[kind];
}

function toDraft(
  kind: ManagedResourceKindName,
  initialResource: DesiredResourceResponse | null,
): ResourceDraftState {
  return resourceKindEntry(kind).toDraft(initialResource);
}

function requireIdentity(draft: ResourceDraftState): void {
  if (draft.namespace.trim().length === 0) {
    throw new Error("Namespace must not be empty.");
  }

  if (draft.name.trim().length === 0) {
    throw new Error("Name must not be empty.");
  }
}

function buildPayload(draft: ResourceDraftState): ResourceWritePayload {
  requireIdentity(draft);
  return resourceKindEntry(draft.kind).buildPayload(draft);
}

function kindBadge(kind: ManagedResourceKindName): string {
  return kind.replace(/([A-Z])/g, " $1").trim();
}

export interface ResourceEditorFormProps {
  companyId: string;
  kind: ManagedResourceKindName;
  mode: "create" | "edit";
  initialResource?: DesiredResourceResponse | null;
  loading?: boolean;
  mutationError?: ApiError | Error | null;
  successMessage?: string | null;
  submitLabel?: string;
  onSubmit: (payload: ResourceWritePayload) => Promise<void>;
  onPreview?: (payload: ResourceWritePayload) => void;
}

export function ResourceEditorForm({
  companyId,
  kind,
  mode,
  initialResource = null,
  loading = false,
  mutationError = null,
  successMessage = null,
  submitLabel,
  onSubmit,
  onPreview,
}: ResourceEditorFormProps) {
  const [draft, setDraft] = useState<ResourceDraftState>(() =>
    toDraft(kind, initialResource),
  );
  const [fieldError, setFieldError] = useState<string | null>(null);
  const validationDetails = useMemo(
    () => readValidationDetails(mutationError),
    [mutationError],
  );

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldError(null);

    try {
      const payload = buildPayload(draft);
      void onSubmit(payload).catch((error: unknown) => {
        setFieldError(
          error instanceof Error ? error.message : "Unable to save resource.",
        );
      });
    } catch (error) {
      setFieldError(
        error instanceof Error ? error.message : "Unable to save resource.",
      );
    }
  }

  function handlePreview() {
    if (!onPreview) {
      return;
    }

    setFieldError(null);
    try {
      onPreview(buildPayload(draft));
    } catch (error) {
      setFieldError(
        error instanceof Error ? error.message : "Unable to preview resource.",
      );
    }
  }

  const lockedIdentity = mode === "edit";
  const actionLabel =
    submitLabel ?? (mode === "create" ? `Create ${kind}` : `Save ${kind}`);

  function renderTypeFields() {
    return resourceKindEntry(draft.kind).render({
      companyId,
      draft,
      loading,
      mode,
      validationDetails,
      setDraft,
    });
  }

  return (
    <form
      className={`workspace-card ${styles["resource-editor-form"]}`}
      onSubmit={handleSubmit}
    >
      <div className="card-heading">
        <p className="state-eyebrow">Configuration</p>
        <span className="tag">{kindBadge(kind)}</span>
      </div>

      <div className={styles["resource-editor-grid"]}>
        <label className="field">
          <span>
            Namespace
            {lockedIdentity ? (
              <small className={styles["identity-lock"]}>locked</small>
            ) : null}
          </span>
          <input
            disabled={loading || lockedIdentity}
            name="namespace"
            value={draft.namespace}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                namespace: event.target.value,
              }))
            }
          />
        </label>

        <label className="field">
          <span>
            Name
            {lockedIdentity ? (
              <small className={styles["identity-lock"]}>locked</small>
            ) : null}
          </span>
          <input
            disabled={loading || lockedIdentity}
            name="name"
            value={draft.name}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                name: event.target.value,
              }))
            }
          />
        </label>

        {renderTypeFields()}
      </div>

      {(fieldError || mutationError || successMessage) && (
        <div className={styles["resource-editor-feedback"]} aria-live="polite">
          {fieldError ? <p className="form-error">{fieldError}</p> : null}
          {mutationError ? (
            <div className="form-error">
              <p>{mutationError.message}</p>
              <ErrorList
                details={validationDetails.map(
                  (item) => `${item.field}: ${item.message}`,
                )}
              />
            </div>
          ) : null}
          {successMessage ? (
            <p className="form-success">{successMessage}</p>
          ) : null}
        </div>
      )}

      <div className={styles["resource-editor-actions"]}>
        <button className="primary-button" type="submit" disabled={loading}>
          {loading ? "Saving..." : actionLabel}
        </button>
        {onPreview ? (
          <button
            className="secondary-button"
            type="button"
            disabled={loading}
            onClick={handlePreview}
          >
            Preview manifest
          </button>
        ) : null}
      </div>
      <p className={styles["resource-editor-hint"]}>
        Validated by the hosted API before becoming desired state.
      </p>
    </form>
  );
}
