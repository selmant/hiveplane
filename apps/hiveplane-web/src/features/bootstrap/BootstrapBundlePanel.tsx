import styles from "./BootstrapPage.module.css";

export interface BootstrapBundleResponse {
  cluster_id: string;
  cluster_name: string;
  namespace: string;
  helm_release_name: string;
  archive_name: string;
  chart_directory: string;
  values_file_name: string;
  install_readme_name: string;
  download_path: string;
}

export interface BootstrapBundlePanelProps {
  bundle: BootstrapBundleResponse | null;
  busy?: boolean;
  error?: string | null;
  onDownload: () => Promise<void>;
}

function MetadataField({ label, value }: { label: string; value: string }) {
  return (
    <div className={styles["bootstrap-metadata-item"]}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

export function BootstrapBundlePanel({
  bundle,
  busy = false,
  error = null,
  onDownload,
}: BootstrapBundlePanelProps) {
  return (
    <aside
      className={`workspace-card ${styles["bootstrap-bundle-panel"]} bootstrap-bundle-panel`}
    >
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Bundle output</p>
          <h3>{bundle ? bundle.archive_name : "No bundle generated yet"}</h3>
        </div>
        <span className="tag">{bundle ? "Ready" : "Waiting"}</span>
      </div>

      <p className="card-copy">
        {bundle
          ? "The archive was rendered by the hosted API and can be downloaded directly from the control plane."
          : "Generate a bundle to inspect the hosted metadata and download the archive."}
      </p>

      {bundle ? (
        <div className={styles["bootstrap-metadata-grid"]}>
          <MetadataField label="Cluster ID" value={bundle.cluster_id} />
          <MetadataField label="Cluster name" value={bundle.cluster_name} />
          <MetadataField label="Namespace" value={bundle.namespace} />
          <MetadataField
            label="Helm release"
            value={bundle.helm_release_name}
          />
          <MetadataField
            label="Chart directory"
            value={bundle.chart_directory}
          />
          <MetadataField label="Values file" value={bundle.values_file_name} />
          <MetadataField
            label="Install readme"
            value={bundle.install_readme_name}
          />
          <MetadataField label="Download path" value={bundle.download_path} />
        </div>
      ) : null}

      <div className={styles["bootstrap-panel-actions"]}>
        <button
          className="secondary-button"
          type="button"
          disabled={busy || bundle === null}
          onClick={() => {
            void onDownload();
          }}
        >
          {busy ? "Preparing download..." : "Download archive"}
        </button>
      </div>

      {error ? <p className="form-error">{error}</p> : null}
    </aside>
  );
}
