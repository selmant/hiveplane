import styles from "./BootstrapPage.module.css";
import { formatTime } from "../../lib/formatTime";

export type RiskSeverity = "low" | "medium" | "high";
export type PreflightStatus = "pass" | "warn" | "blocked";

export interface RbacRuleSummary {
  component: string;
  scope: string;
  resources: string[];
  verbs: string[];
  rationale: string;
  severity: RiskSeverity;
}

export interface RbacRiskSummary {
  id: string;
  severity: RiskSeverity;
  title: string;
  detail: string;
}

export interface RbacPostureResponse {
  install_scope: string;
  cluster_registered: boolean;
  operator: {
    install_scope: string;
    service_account_name: string;
    cluster_role_name: string;
    namespace: string | null;
    rules: RbacRuleSummary[];
  };
  agent_runtime: {
    role_kind: string;
    binding_kind: string;
    service_account_name_prefix: string;
    automount_service_account_token: boolean;
    rules: RbacRuleSummary[];
  };
  risks: RbacRiskSummary[];
  next_step: string;
}

export interface RbacPreflightCheck {
  id: string;
  status: PreflightStatus;
  title: string;
  detail: string;
}

export interface RbacPreflightResponse {
  status: PreflightStatus;
  install_scope: string;
  cluster_registered: boolean;
  namespace: string | null;
  checks: RbacPreflightCheck[];
  summary: string;
  next_step: string;
  reported_at: string | null;
}

function severityTone(severity: RiskSeverity): string {
  switch (severity) {
    case "high":
      return "state-pill state-pill-danger";
    case "medium":
      return "state-pill state-pill-warning";
    case "low":
      return "state-pill state-pill-info";
    default:
      return "state-pill";
  }
}

function preflightTone(status: PreflightStatus): string {
  switch (status) {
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

function ruleSummary(rule: RbacRuleSummary): string {
  return `${rule.resources.join(", ")} · ${rule.verbs.join(", ")}`;
}

export function SecurityPostureCard({
  posture,
  preflight,
  preflightError,
  preflightBusy = false,
  onRunPreflight,
}: {
  posture: RbacPostureResponse;
  preflight: RbacPreflightResponse | null;
  preflightError?: string | null;
  preflightBusy?: boolean;
  onRunPreflight: () => Promise<void>;
}) {
  return (
    <article className={`workspace-card ${styles["security-card"]}`}>
      <div className="card-heading">
        <div>
          <p className="state-eyebrow">Security posture</p>
          <h3>RBAC visibility for the current install model</h3>
        </div>
        <span className="state-pill state-pill-neutral">
          {posture.install_scope}
        </span>
      </div>

      <p className="card-copy">
        The current chart installs a cluster-wide operator identity and a
        per-agent namespace Role. This view explains the repo’s current intent
        alongside the latest live cluster preflight when the operator reports
        it.
      </p>

      <div className={styles["bootstrap-form-actions"]}>
        <button
          className="secondary-button"
          type="button"
          disabled={preflightBusy}
          onClick={() => {
            void onRunPreflight();
          }}
        >
          {preflightBusy ? "Running preflight..." : "Run preflight"}
        </button>
        <p className={styles["bootstrap-form-hint"]}>
          Preflight returns the latest operator-reported Kubernetes access
          review when available.
        </p>
      </div>

      <div className={styles["security-meta-grid"]}>
        <div className={styles["bootstrap-metadata-item"]}>
          <span>Operator service account</span>
          <strong>{posture.operator.service_account_name}</strong>
        </div>
        <div className={styles["bootstrap-metadata-item"]}>
          <span>Operator cluster role</span>
          <strong>{posture.operator.cluster_role_name}</strong>
        </div>
        <div className={styles["bootstrap-metadata-item"]}>
          <span>Cluster namespace</span>
          <strong>{posture.operator.namespace ?? "Not registered yet"}</strong>
        </div>
        <div className={styles["bootstrap-metadata-item"]}>
          <span>Agent runtime token</span>
          <strong>
            {posture.agent_runtime.automount_service_account_token
              ? "Automounted"
              : "Automount disabled"}
          </strong>
        </div>
      </div>

      {(preflight || preflightError) && (
        <div className={styles["security-section"]}>
          <div className="card-heading">
            <div>
              <p className="state-eyebrow">Preflight result</p>
            </div>
            {preflight ? (
              <span className={preflightTone(preflight.status)}>
                {preflight.status}
              </span>
            ) : null}
          </div>
          {preflightError ? (
            <p className="form-error">{preflightError}</p>
          ) : null}
          {preflight ? (
            <>
              <p className="card-copy">{preflight.summary}</p>
              {preflight.reported_at ? (
                <p className={styles["bootstrap-form-hint"]}>
                  Live report received {formatTime(preflight.reported_at)}
                </p>
              ) : null}
              <div className={styles["security-risk-list"]}>
                {preflight.checks.map((check) => (
                  <div key={check.id} className={styles["security-risk"]}>
                    <div className={styles["security-rule-header"]}>
                      <strong>{check.title}</strong>
                      <span className={preflightTone(check.status)}>
                        {check.status}
                      </span>
                    </div>
                    <p className="card-copy">{check.detail}</p>
                  </div>
                ))}
              </div>
              <p className={styles["bootstrap-form-hint"]}>
                {preflight.next_step}
              </p>
            </>
          ) : null}
        </div>
      )}

      <div className={styles["security-section"]}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Operator rules</p>
          </div>
        </div>
        <div className={styles["security-rule-list"]}>
          {posture.operator.rules.map((rule) => (
            <div
              key={`operator-${rule.component}`}
              className={styles["security-rule"]}
            >
              <div className={styles["security-rule-header"]}>
                <strong>{rule.component}</strong>
                <span className={severityTone(rule.severity)}>
                  {rule.severity}
                </span>
              </div>
              <p className={styles["security-rule-summary"]}>
                {ruleSummary(rule)}
              </p>
              <p className="card-copy">{rule.rationale}</p>
            </div>
          ))}
        </div>
      </div>

      <div className={styles["security-section"]}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Agent runtime rules</p>
          </div>
        </div>
        <div className={styles["security-rule-list"]}>
          {posture.agent_runtime.rules.map((rule) => (
            <div
              key={`agent-${rule.component}`}
              className={styles["security-rule"]}
            >
              <div className={styles["security-rule-header"]}>
                <strong>{rule.component}</strong>
                <span className={severityTone(rule.severity)}>
                  {rule.severity}
                </span>
              </div>
              <p className={styles["security-rule-summary"]}>
                {ruleSummary(rule)}
              </p>
              <p className="card-copy">{rule.rationale}</p>
            </div>
          ))}
        </div>
      </div>

      <div className={styles["security-section"]}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Known risks</p>
          </div>
        </div>
        <div className={styles["security-risk-list"]}>
          {posture.risks.map((risk) => (
            <div key={risk.id} className={styles["security-risk"]}>
              <div className={styles["security-rule-header"]}>
                <strong>{risk.title}</strong>
                <span className={severityTone(risk.severity)}>
                  {risk.severity}
                </span>
              </div>
              <p className="card-copy">{risk.detail}</p>
            </div>
          ))}
        </div>
      </div>

      <p className={styles["bootstrap-form-hint"]}>{posture.next_step}</p>
    </article>
  );
}
