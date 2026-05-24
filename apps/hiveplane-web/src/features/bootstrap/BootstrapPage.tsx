import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import styles from "./BootstrapPage.module.css";

import { AsyncState } from "../common/AsyncState";
import { apiFetch, apiRequest, ApiError } from "../../lib/api";
import { downloadTextFile } from "../../lib/download";
import {
  ClusterStatusCard,
  type CurrentClusterResponse,
} from "../cluster/ClusterStatusCard";
import {
  BootstrapBundlePanel,
  type BootstrapBundleResponse,
} from "./BootstrapBundlePanel";
import {
  BootstrapSettingsForm,
  type BootstrapSettings,
} from "./BootstrapSettingsForm";
import {
  SecurityPostureCard,
  type RbacPreflightResponse,
  type RbacPostureResponse,
} from "./SecurityPostureCard";

interface CompanyResponse {
  id: string;
  display_name: string;
  slug: string;
}

interface BootstrapPageProps {
  companyId: string;
}

function buildDefaultSettings(companySlug: string): BootstrapSettings {
  return {
    clusterName: `${companySlug}-cluster`,
    namespace: "hiveplane",
    helmReleaseName: "hiveplane",
  };
}

function downloadFilename(
  contentDisposition: string | null,
  fallback: string,
): string {
  if (!contentDisposition) {
    return fallback;
  }

  const match = /filename="?([^"]+)"?/i.exec(contentDisposition);
  return match?.[1] ?? fallback;
}

async function loadCurrentCluster(): Promise<CurrentClusterResponse | null> {
  try {
    return await apiRequest<CurrentClusterResponse>("/clusters/current");
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) {
      return null;
    }

    throw error;
  }
}

export function BootstrapPage({ companyId }: BootstrapPageProps) {
  const companyQuery = useQuery({
    queryKey: ["bootstrap-company", companyId],
    queryFn: () => apiRequest<CompanyResponse>("/companies/current"),
  });

  const clusterQuery = useQuery({
    queryKey: ["bootstrap-cluster", companyId],
    queryFn: loadCurrentCluster,
    enabled: companyQuery.isSuccess,
    retry: false,
  });
  const securityQuery = useQuery({
    queryKey: ["bootstrap-security", companyId],
    queryFn: () => apiRequest<RbacPostureResponse>("/security/rbac-posture"),
    enabled: companyQuery.isSuccess,
  });

  const [settings, setSettings] = useState<BootstrapSettings | null>(null);
  const [bundle, setBundle] = useState<BootstrapBundleResponse | null>(null);
  const [submitMessage, setSubmitMessage] = useState<string | null>(null);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [preflightResult, setPreflightResult] =
    useState<RbacPreflightResponse | null>(null);
  const [preflightError, setPreflightError] = useState<string | null>(null);
  const [generating, setGenerating] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [runningPreflight, setRunningPreflight] = useState(false);

  useEffect(() => {
    if (settings || !companyQuery.data || clusterQuery.isLoading) {
      return;
    }

    if (clusterQuery.data) {
      setSettings({
        clusterName: clusterQuery.data.cluster_name,
        namespace: clusterQuery.data.namespace,
        helmReleaseName: clusterQuery.data.helm_release_name,
      });
      return;
    }

    setSettings(buildDefaultSettings(companyQuery.data.slug));
  }, [clusterQuery.data, clusterQuery.isLoading, companyQuery.data, settings]);

  async function handleGenerate(nextSettings: BootstrapSettings) {
    setGenerating(true);
    setSubmitMessage(null);
    setDownloadError(null);

    try {
      const response = await apiRequest<BootstrapBundleResponse>(
        "/bootstrap/bundle",
        {
          method: "POST",
          body: {
            cluster_name: nextSettings.clusterName,
            namespace: nextSettings.namespace,
            helm_release_name: nextSettings.helmReleaseName,
          },
        },
      );

      setBundle(response);
      setSubmitMessage(`Generated ${response.archive_name}.`);
    } finally {
      setGenerating(false);
    }
  }

  async function handleDownload() {
    setDownloading(true);
    setDownloadError(null);

    try {
      const response = await apiFetch("/bootstrap/bundle/download");
      if (!response.ok) {
        throw new Error(`Download failed with status ${response.status}.`);
      }

      const blob = await response.blob();
      const filename = downloadFilename(
        response.headers.get("content-disposition"),
        bundle?.archive_name ?? "hiveplane-bootstrap.tar.gz",
      );
      downloadTextFile({
        filename,
        mimeType: blob.type || "application/gzip",
        content: blob,
      });
    } catch (error) {
      setDownloadError(
        error instanceof Error
          ? error.message
          : "Unable to download bootstrap bundle.",
      );
    } finally {
      setDownloading(false);
    }
  }

  async function handleRunPreflight() {
    setRunningPreflight(true);
    setPreflightError(null);

    try {
      const response = await apiRequest<RbacPreflightResponse>(
        "/security/rbac-preflight",
        {
          method: "POST",
        },
      );
      setPreflightResult(response);
    } catch (error) {
      setPreflightError(
        error instanceof Error
          ? error.message
          : "Unable to run RBAC preflight.",
      );
    } finally {
      setRunningPreflight(false);
    }
  }

  if (companyQuery.isLoading || (!companyQuery.data && !companyQuery.error)) {
    return (
      <AsyncState
        title="Bootstrap workspace"
        description="Loading the signed-in company before showing bootstrap settings."
        loading
      >
        <></>
      </AsyncState>
    );
  }

  if (companyQuery.error) {
    return (
      <AsyncState
        title="Bootstrap workspace"
        description="Unable to load the company context."
        loading={false}
        error={
          companyQuery.error instanceof Error
            ? companyQuery.error.message
            : null
        }
      >
        <></>
      </AsyncState>
    );
  }

  const initialSettings =
    settings ??
    (clusterQuery.data
      ? {
          clusterName: clusterQuery.data.cluster_name,
          namespace: clusterQuery.data.namespace,
          helmReleaseName: clusterQuery.data.helm_release_name,
        }
      : buildDefaultSettings(companyQuery.data.slug));
  const settingsFormKey = [
    initialSettings.clusterName,
    initialSettings.namespace,
    initialSettings.helmReleaseName,
  ].join(":");

  return (
    <section className={styles["bootstrap-page"]}>
      <div className={`workspace-card ${styles["bootstrap-hero"]}`}>
        <p className="state-eyebrow">Bootstrap bundle</p>
        <h2>
          Edit the install inputs, generate the bundle, and download the
          archive.
        </h2>
        <p className="card-copy">
          The browser only edits the owner-facing settings. The hosted API
          persists the chosen values and renders the bundle server-side.
        </p>
      </div>

      <div className={styles["bootstrap-grid"]}>
        <BootstrapSettingsForm
          key={settingsFormKey}
          initialSettings={initialSettings}
          loading={generating || settings === null}
          successMessage={submitMessage}
          onSubmit={handleGenerate}
        />

        <BootstrapBundlePanel
          bundle={bundle}
          busy={downloading}
          error={downloadError}
          onDownload={handleDownload}
        />
      </div>

      <div className={styles["bootstrap-support-grid"]}>
        <AsyncState
          title="Current cluster"
          description="Loading the current cluster registration."
          loading={clusterQuery.isLoading}
          error={
            clusterQuery.error instanceof Error
              ? clusterQuery.error.message
              : null
          }
          empty={!clusterQuery.data}
          emptyTitle="No cluster has been registered yet."
          emptyDescription="Generate a bootstrap bundle first to set up the cluster."
        >
          {clusterQuery.data ? (
            <ClusterStatusCard
              cluster={clusterQuery.data}
              sessionCompanyId={companyId}
            />
          ) : null}
        </AsyncState>

        <AsyncState
          title="Security posture"
          description="Loading the current RBAC posture summary."
          loading={securityQuery.isLoading}
          error={
            securityQuery.error instanceof Error
              ? securityQuery.error.message
              : null
          }
        >
          {securityQuery.data ? (
            <SecurityPostureCard
              posture={securityQuery.data}
              preflight={preflightResult}
              preflightError={preflightError}
              preflightBusy={runningPreflight}
              onRunPreflight={handleRunPreflight}
            />
          ) : null}
        </AsyncState>
      </div>
    </section>
  );
}
