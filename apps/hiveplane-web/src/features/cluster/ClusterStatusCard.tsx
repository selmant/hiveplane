import styles from "./ClusterStatusCard.module.css";

type ClusterHealth = "pending" | "healthy" | "stale" | (string & {});
type RbacHealth = "pass" | "warn" | "blocked" | (string & {});

export interface CurrentClusterResponse {
  cluster_id: string;
  cluster_name: string;
  namespace: string;
  helm_release_name: string;
  registered_at: string | null;
  last_heartbeat_at: string | null;
  kubernetes_version: string | null;
  operator_version: string | null;
  connection_health: ClusterHealth;
  rbac_health?: RbacHealth | null;
  rbac_reported_at?: string | null;
  rbac_blocked_checks?: number | null;
  rbac_warn_checks?: number | null;
}

export interface ClusterStatusCardProps {
  cluster: CurrentClusterResponse;
  sessionCompanyId: string;
}

function formatTimestamp(value: string | null): string {
  if (!value) {
    return "Not recorded";
  }

  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function healthLabel(health: ClusterHealth): string {
  switch (health) {
    case "healthy":
      return "Connected";
    case "pending":
      return "Waiting";
    case "stale":
      return "Heartbeat stale";
    default:
      return health;
  }
}

function healthTone(health: ClusterHealth): string {
  switch (health) {
    case "healthy":
      return "state-pill state-pill-positive";
    case "pending":
      return "state-pill state-pill-neutral";
    case "stale":
      return "state-pill state-pill-warning";
    default:
      return "state-pill";
  }
}

function rbacHealthLabel(health: RbacHealth): string {
  switch (health) {
    case "pass":
      return "RBAC passing";
    case "warn":
      return "RBAC warnings";
    case "blocked":
      return "RBAC blocked";
    default:
      return health;
  }
}

function rbacHealthTone(health: RbacHealth): string {
  switch (health) {
    case "pass":
      return "state-pill state-pill-positive";
    case "warn":
      return "state-pill state-pill-warning";
    case "blocked":
      return "state-pill state-pill-danger";
    default:
      return "state-pill";
  }
}

function ClusterMeta({ label, value }: { label: string; value: string }) {
  return (
    <div className={styles["cluster-meta"]}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

export function ClusterStatusCard({
  cluster,
  sessionCompanyId,
}: ClusterStatusCardProps) {
  const hasRbacReport =
    cluster.rbac_health !== undefined ||
    cluster.rbac_reported_at !== undefined ||
    cluster.rbac_blocked_checks !== undefined ||
    cluster.rbac_warn_checks !== undefined;
  const blockedChecks = cluster.rbac_blocked_checks ?? 0;
  const warnChecks = cluster.rbac_warn_checks ?? 0;

  return (
    <article className="workspace-card cluster-card">
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Cluster</p>
          <h3>{cluster.cluster_name}</h3>
        </div>
        <span className={healthTone(cluster.connection_health)}>
          {healthLabel(cluster.connection_health)}
        </span>
      </div>

      <p className="card-copy">
        The signed-in company <code>{sessionCompanyId}</code> is wired to
        namespace <code>{cluster.namespace}</code> and release{" "}
        <code>{cluster.helm_release_name}</code>.
      </p>

      <div className={styles["cluster-meta-grid"]}>
        <ClusterMeta label="Cluster ID" value={cluster.cluster_id} />
        <ClusterMeta
          label="Registered"
          value={formatTimestamp(cluster.registered_at)}
        />
        <ClusterMeta
          label="Last heartbeat"
          value={formatTimestamp(cluster.last_heartbeat_at)}
        />
        <ClusterMeta
          label="Versions"
          value={`${cluster.kubernetes_version ?? "unknown"} / ${
            cluster.operator_version ?? "unknown"
          }`}
        />
      </div>

      {hasRbacReport ? (
        <div className={styles["cluster-rbac-section"]}>
          <div className={styles["cluster-rbac-heading"]}>
            <div>
              <p className="state-eyebrow">RBAC audit</p>
              {cluster.rbac_reported_at ? (
                <span>
                  Last audit {formatTimestamp(cluster.rbac_reported_at)}
                </span>
              ) : null}
            </div>
            {cluster.rbac_health ? (
              <span className={rbacHealthTone(cluster.rbac_health)}>
                {rbacHealthLabel(cluster.rbac_health)}
              </span>
            ) : null}
          </div>

          <div className={styles["cluster-rbac-grid"]}>
            <div>
              <span>Blocked checks</span>
              <strong>{blockedChecks} blocked</strong>
              <p>Missing critical permissions reported by preflight.</p>
            </div>
            <div>
              <span>Warning checks</span>
              <strong>
                {warnChecks} {warnChecks === 1 ? "warning" : "warnings"}
              </strong>
              <p>Broad or incomplete RBAC review findings.</p>
            </div>
          </div>
        </div>
      ) : null}
    </article>
  );
}
