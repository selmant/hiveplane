import { useState, type FormEvent } from "react";
import styles from "./BootstrapPage.module.css";

export interface BootstrapSettings {
  clusterName: string;
  namespace: string;
  helmReleaseName: string;
}

export interface BootstrapSettingsFormProps {
  initialSettings: BootstrapSettings;
  loading?: boolean;
  error?: string | null;
  successMessage?: string | null;
  onSubmit: (settings: BootstrapSettings) => Promise<void>;
}

interface BootstrapSettingsDraft {
  clusterName: string;
  namespace: string;
  helmReleaseName: string;
}

function settingsToDraft(settings: BootstrapSettings): BootstrapSettingsDraft {
  return {
    clusterName: settings.clusterName,
    namespace: settings.namespace,
    helmReleaseName: settings.helmReleaseName,
  };
}

function draftToSettings(draft: BootstrapSettingsDraft): BootstrapSettings {
  const clusterName = draft.clusterName.trim();
  const namespace = draft.namespace.trim();
  const helmReleaseName = draft.helmReleaseName.trim();

  if (clusterName.length === 0) {
    throw new Error("Enter a cluster name.");
  }

  if (namespace.length === 0) {
    throw new Error("Enter a namespace.");
  }

  if (helmReleaseName.length === 0) {
    throw new Error("Enter a Helm release name.");
  }

  return {
    clusterName,
    namespace,
    helmReleaseName,
  };
}

export function BootstrapSettingsForm({
  initialSettings,
  loading = false,
  error = null,
  successMessage = null,
  onSubmit,
}: BootstrapSettingsFormProps) {
  const [draft, setDraft] = useState<BootstrapSettingsDraft>(() =>
    settingsToDraft(initialSettings),
  );
  const [fieldError, setFieldError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldError(null);

    try {
      const nextSettings = draftToSettings(draft);
      void onSubmit(nextSettings).catch((submitError: unknown) => {
        setFieldError(
          submitError instanceof Error
            ? submitError.message
            : "Unable to generate bundle.",
        );
      });
    } catch (submitError) {
      setFieldError(
        submitError instanceof Error
          ? submitError.message
          : "Unable to generate bundle.",
      );
    }
  }

  return (
    <form
      className={`workspace-card ${styles["bootstrap-form"]}`}
      onSubmit={handleSubmit}
    >
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Bootstrap settings</p>
          <h3>Edit the cluster inputs before generating the archive.</h3>
        </div>
        <span className="tag">Hosted API</span>
      </div>

      <div className={styles["bootstrap-form-grid"]}>
        <label className="field">
          <span>Cluster name</span>
          <input
            disabled={loading}
            name="clusterName"
            value={draft.clusterName}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                clusterName: event.target.value,
              }))
            }
          />
        </label>

        <label className="field">
          <span>Namespace</span>
          <input
            disabled={loading}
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
          <span>Helm release name</span>
          <input
            disabled={loading}
            name="helmReleaseName"
            value={draft.helmReleaseName}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                helmReleaseName: event.target.value,
              }))
            }
          />
        </label>
      </div>

      <div className={styles["bootstrap-form-actions"]}>
        <button className="primary-button" type="submit" disabled={loading}>
          {loading ? "Generating..." : "Generate bundle"}
        </button>
        <p className={styles["bootstrap-form-hint"]}>
          The hosted API persists these values before rendering the bundle.
        </p>
      </div>

      {(fieldError || error || successMessage) && (
        <div className={styles["bootstrap-form-feedback"]} aria-live="polite">
          {fieldError ? <p className="form-error">{fieldError}</p> : null}
          {error ? <p className="form-error">{error}</p> : null}
          {successMessage ? (
            <p className="form-success">{successMessage}</p>
          ) : null}
        </div>
      )}
    </form>
  );
}
