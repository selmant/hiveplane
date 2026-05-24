import type { ReactNode } from "react";
import styles from "./ManifestPreview.module.css";

export interface ManifestPreviewProps {
  kind: string;
  namespace: string;
  name: string;
  sourceLabel: string;
  yaml: string;
  busy?: boolean;
  onDownload: () => void;
  children?: ReactNode;
}

function PreviewStat({ label, value }: { label: string; value: string }) {
  return (
    <div className={styles["manifest-stat"]}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

export function ManifestPreview({
  kind,
  namespace,
  name,
  sourceLabel,
  yaml,
  busy = false,
  onDownload,
  children,
}: ManifestPreviewProps) {
  return (
    <section className="manifest-preview">
      <div className="workspace-card">
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Rendered manifest</p>
            <h2>
              {kind} {namespace}/{name}
            </h2>
            <p className="card-copy">
              The hosted API rendered this YAML from the selected resource
              payload.
            </p>
          </div>
          <span className="state-pill state-pill-neutral">{sourceLabel}</span>
        </div>

        <div className={styles["manifest-stats"]}>
          <PreviewStat label="Kind" value={kind} />
          <PreviewStat label="Namespace" value={namespace} />
          <PreviewStat label="Name" value={name} />
        </div>

        <div className={styles["manifest-actions"]}>
          <button
            className="primary-button"
            type="button"
            disabled={busy}
            onClick={onDownload}
          >
            {busy ? "Preparing..." : "Download YAML"}
          </button>
          {children}
        </div>
      </div>

      <div className={`workspace-card ${styles["manifest-code-card"]}`}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">YAML preview</p>
            <h3>Server-rendered output</h3>
          </div>
          <code>{`${kind}:${namespace}/${name}`}</code>
        </div>
        <pre className={styles["manifest-code"]}>{yaml}</pre>
      </div>
    </section>
  );
}
