import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import { openSignedInRoute } from "../mock-runtime";
import {
  exactRoute,
  readExactStringParam,
  readStringArrayParam,
  readStringParam,
} from "./shared";

type BootstrapFieldKey = "clusterName" | "namespace" | "helmReleaseName";

const bootstrapValidationMessages: Record<BootstrapFieldKey, string> = {
  clusterName: "Enter a cluster name.",
  namespace: "Enter a namespace.",
  helmReleaseName: "Enter a Helm release name.",
};

function deferredPromise() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });

  return { promise, resolve };
}

function bootstrapSubmitButton(page: Page) {
  return page.locator(".bootstrap-form button[type='submit']");
}

function bundleDownloadButton(page: Page) {
  return page.locator(
    ".bootstrap-bundle-panel .bootstrap-panel-actions button",
  );
}

function bundleArchiveHeading(page: Page) {
  return page.locator(".bootstrap-bundle-panel .card-heading h3");
}

function bundleStatePill(page: Page) {
  return page.locator(".bootstrap-bundle-panel .tag");
}

function bundleMetadataValue(page: Page, label: string) {
  return page
    .locator(".bootstrap-metadata-item")
    .filter({ has: page.locator("span", { hasText: label }) })
    .locator("strong");
}

function bootstrapField(page: Page, field: BootstrapFieldKey) {
  return page.locator(`.bootstrap-form input[name='${field}']:not([disabled])`);
}

async function fillBootstrapSettings(
  page: Page,
  overrides: Partial<Record<BootstrapFieldKey, string>> = {},
) {
  const values: Record<BootstrapFieldKey, string> = {
    clusterName: overrides.clusterName ?? "demo-cluster",
    namespace: overrides.namespace ?? "hiveplane-system",
    helmReleaseName: overrides.helmReleaseName ?? "hiveplane",
  };

  await bootstrapField(page, "clusterName").fill(values.clusterName);
  await bootstrapField(page, "namespace").fill(values.namespace);
  await bootstrapField(page, "helmReleaseName").fill(values.helmReleaseName);
}

async function generateBootstrapBundle(
  page: Page,
  overrides: Partial<Record<BootstrapFieldKey, string>> = {},
) {
  await fillBootstrapSettings(page, overrides);
  await bootstrapSubmitButton(page).click();
}

export async function executeBootstrapScenario(
  page: Page,
  scenario: MockScenario<"bootstrap">,
): Promise<void> {
  switch (scenario.template) {
    case "bootstrap-defaults": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.text("missing", 404);
          }),
        ],
      });
      await expect(page.getByLabel("Cluster name")).toHaveValue("acme-cluster");
      await expect(page.getByLabel("Namespace")).toHaveValue("hiveplane");
      await expect(page.getByLabel("Helm release name")).toHaveValue(
        "hiveplane",
      );
      return;
    }
    case "bootstrap-prefilled": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(page.getByLabel("Cluster name")).toHaveValue("kind-dev");
      await expect(page.getByLabel("Namespace")).toHaveValue(
        "hiveplane-system",
      );
      await expect(page.getByLabel("Helm release name")).toHaveValue(
        "hiveplane-dev",
      );
      return;
    }
    case "bootstrap-generate-success": {
      await openSignedInRoute(page, "/bootstrap");
      await fillBootstrapSettings(page, { helmReleaseName: "hiveplane-demo" });
      await bootstrapSubmitButton(page).click();
      await expect(
        page.getByText("Generated demo-cluster-bootstrap.tar.gz."),
      ).toBeVisible();
      await expect(page.getByText("Download path")).toBeVisible();
      return;
    }
    case "bootstrap-validation": {
      const field = readExactStringParam(scenario.params, "field", [
        "clusterName",
        "namespace",
        "helmReleaseName",
      ] as const);
      await openSignedInRoute(page, "/bootstrap");
      await bootstrapField(page, field).fill("");
      await bootstrapSubmitButton(page).click();
      await expect(
        page.getByText(bootstrapValidationMessages[field]),
      ).toBeVisible();
      return;
    }
    case "bootstrap-generate-error": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("POST", "/v1/bootstrap/bundle", async (context) => {
            await context.apiError(500, "Unable to generate bundle.");
          }),
        ],
      });
      await fillBootstrapSettings(page, { helmReleaseName: "hiveplane-demo" });
      await bootstrapSubmitButton(page).click();
      await expect(page.getByText("Unable to generate bundle.")).toBeVisible();
      return;
    }
    case "bootstrap-download-disabled": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(bundleDownloadButton(page)).toBeDisabled();
      return;
    }
    case "bootstrap-download-success": {
      await openSignedInRoute(page, "/bootstrap");
      await bootstrapField(page, "clusterName").fill("demo-cluster");
      await bootstrapSubmitButton(page).click();
      const download = page.waitForEvent("download");
      await bundleDownloadButton(page).click();
      expect((await download).suggestedFilename()).toBe(
        "demo-cluster-bootstrap.tar.gz",
      );
      return;
    }
    case "bootstrap-download-error": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute(
            "GET",
            "/v1/bootstrap/bundle/download",
            async (context) => {
              await context.text("download failed", 500);
            },
          ),
        ],
      });
      await bootstrapField(page, "clusterName").fill("demo-cluster");
      await bootstrapSubmitButton(page).click();
      await bundleDownloadButton(page).click();
      await expect(
        page.getByText("Download failed with status 500."),
      ).toBeVisible();
      return;
    }
    case "bootstrap-company-error": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/companies/current", async (context) => {
            await context.apiError(500, "Unable to load company context.");
          }),
        ],
      });
      await expect(
        page.getByText("Unable to load company context."),
      ).toBeVisible();
      return;
    }
    case "bootstrap-cluster-error": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.apiError(500, "Cluster route failed.");
          }),
        ],
      });
      await expect(page.getByText("Cluster route failed.")).toBeVisible();
      await expect(page.getByLabel("Cluster name")).toHaveValue("acme-cluster");
      return;
    }
    case "bootstrap-cluster-empty": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.text("missing", 404);
          }),
        ],
      });
      await expect(
        page.getByText("No cluster has been registered yet."),
      ).toBeVisible();
      return;
    }
    case "bootstrap-mobile": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(page.getByLabel("Cluster name")).toBeVisible();
      await expect(bootstrapSubmitButton(page)).toBeVisible();
      return;
    }
    case "bootstrap-long-cluster-name": {
      const longName = "a".repeat(63);
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page, { clusterName: longName });
      await expect(bundleArchiveHeading(page)).toHaveText(
        `${longName}-bootstrap.tar.gz`,
      );
      return;
    }
    case "bootstrap-special-chars-namespace": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page, { namespace: "my-ns.prod" });
      await expect(
        page.getByText("Generated demo-cluster-bootstrap.tar.gz."),
      ).toBeVisible();
      return;
    }
    case "bootstrap-regenerate-after-success": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page, { clusterName: "first-cluster" });
      await expect(bundleArchiveHeading(page)).toHaveText(
        "first-cluster-bootstrap.tar.gz",
      );
      await bootstrapField(page, "clusterName").fill("second-cluster");
      await bootstrapSubmitButton(page).click();
      await expect(bundleArchiveHeading(page)).toHaveText(
        "second-cluster-bootstrap.tar.gz",
      );
      return;
    }
    case "bootstrap-form-state-after-error": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("POST", "/v1/bootstrap/bundle", async (context) => {
            await context.apiError(500, "Unable to generate bundle.");
          }),
        ],
      });
      await generateBootstrapBundle(page, {
        clusterName: "my-cluster",
        namespace: "my-namespace",
        helmReleaseName: "my-release",
      });
      await expect(page.getByText("Unable to generate bundle.")).toBeVisible();
      await expect(page.getByLabel("Cluster name")).toHaveValue("my-cluster");
      await expect(page.getByLabel("Namespace")).toHaveValue("my-namespace");
      await expect(page.getByLabel("Helm release name")).toHaveValue(
        "my-release",
      );
      return;
    }
    case "bootstrap-generate-loading-state": {
      const pendingResponse = deferredPromise();
      const requestStarted = deferredPromise();
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("POST", "/v1/bootstrap/bundle", async (context) => {
            requestStarted.resolve();
            await pendingResponse.promise;
            await context.json({
              cluster_id: "c-1",
              cluster_name: "demo-cluster",
              namespace: "hiveplane-system",
              helm_release_name: "hiveplane",
              archive_name: "demo-cluster-bootstrap.tar.gz",
            });
          }),
        ],
      });
      const submitButton = bootstrapSubmitButton(page);
      await fillBootstrapSettings(page);
      const submitPromise = submitButton.click();
      await requestStarted.promise;
      await expect(submitButton).toHaveText("Generating...");
      await expect(submitButton).toBeDisabled();
      pendingResponse.resolve();
      await expect(bundleArchiveHeading(page)).toHaveText(
        "demo-cluster-bootstrap.tar.gz",
      );
      await submitPromise;
      return;
    }
    case "bootstrap-all-fields-blank": {
      await openSignedInRoute(page, "/bootstrap");
      await bootstrapField(page, "clusterName").fill("");
      await bootstrapField(page, "namespace").fill("");
      await bootstrapField(page, "helmReleaseName").fill("");
      await bootstrapSubmitButton(page).click();
      await expect(page.getByText("Enter a cluster name.")).toBeVisible();
      return;
    }
    case "bootstrap-two-fields-blank": {
      const clearedFields = readStringArrayParam(
        scenario.params,
        "clearedFields",
      ).map((field) =>
        readExactStringParam({ field }, "field", [
          "clusterName",
          "namespace",
          "helmReleaseName",
        ] as const),
      );
      const expectedMessage = readStringParam(
        scenario.params,
        "expectedMessage",
      );
      await openSignedInRoute(page, "/bootstrap");
      for (const field of clearedFields) {
        await bootstrapField(page, field).fill("");
      }
      await bootstrapSubmitButton(page).click();
      await expect(page.getByText(expectedMessage)).toBeVisible();
      return;
    }
    case "bootstrap-network-abort-generate": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("POST", "/v1/bootstrap/bundle", async (context) => {
            await context.route.abort("connectionfailed");
          }),
        ],
      });
      await generateBootstrapBundle(page);
      await expect(
        page.locator(".bootstrap-form-feedback .form-error"),
      ).toBeVisible();
      return;
    }
    case "bootstrap-network-abort-download": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute(
            "GET",
            "/v1/bootstrap/bundle/download",
            async (context) => {
              await context.route.abort("connectionfailed");
            },
          ),
        ],
      });
      await bootstrapField(page, "clusterName").fill("demo-cluster");
      await bootstrapSubmitButton(page).click();
      await expect(bundleArchiveHeading(page)).toHaveText(
        "demo-cluster-bootstrap.tar.gz",
      );
      await bundleDownloadButton(page).click();
      await expect(
        page.locator(".bootstrap-bundle-panel .form-error"),
      ).toBeVisible();
      return;
    }
    case "bootstrap-company-error-cluster-success": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/companies/current", async (context) => {
            await context.apiError(500, "Unable to load company context.");
          }),
        ],
      });
      await expect(
        page.getByText("Unable to load company context."),
      ).toBeVisible();
      return;
    }
    case "bootstrap-archive-name-display": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page, { clusterName: "test-cluster" });
      await expect(bundleArchiveHeading(page)).toHaveText(
        "test-cluster-bootstrap.tar.gz",
      );
      return;
    }
    case "bootstrap-download-path-display": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page);
      await expect(page.getByText("Download path")).toBeVisible();
      return;
    }
    case "bootstrap-bundle-metadata-complete": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("POST", "/v1/bootstrap/bundle", async (context) => {
            await context.json({
              cluster_id: "cluster-meta-123",
              cluster_name: "metadata-cluster",
              namespace: "ops.system",
              helm_release_name: "hiveplane-meta",
              archive_name: "metadata-cluster-bootstrap.tar.gz",
              chart_directory: "charts/hiveplane-enterprise",
              values_file_name: "values.owner.yaml",
              install_readme_name: "INSTALL-README.md",
              download_path:
                "/v1/bootstrap/bundle/download?cluster=metadata-cluster&flavor=full",
            });
          }),
        ],
      });
      await generateBootstrapBundle(page, {
        clusterName: "metadata-cluster",
        namespace: "ops.system",
        helmReleaseName: "hiveplane-meta",
      });
      await expect(bundleStatePill(page)).toHaveText("Ready");
      await expect(bundleArchiveHeading(page)).toHaveText(
        "metadata-cluster-bootstrap.tar.gz",
      );
      await expect(bundleMetadataValue(page, "Cluster ID")).toHaveText(
        "cluster-meta-123",
      );
      await expect(bundleMetadataValue(page, "Cluster name")).toHaveText(
        "metadata-cluster",
      );
      await expect(bundleMetadataValue(page, "Namespace")).toHaveText(
        "ops.system",
      );
      await expect(bundleMetadataValue(page, "Helm release")).toHaveText(
        "hiveplane-meta",
      );
      await expect(bundleMetadataValue(page, "Chart directory")).toHaveText(
        "charts/hiveplane-enterprise",
      );
      await expect(bundleMetadataValue(page, "Values file")).toHaveText(
        "values.owner.yaml",
      );
      await expect(bundleMetadataValue(page, "Install readme")).toHaveText(
        "INSTALL-README.md",
      );
      await expect(bundleMetadataValue(page, "Download path")).toHaveText(
        "/v1/bootstrap/bundle/download?cluster=metadata-cluster&flavor=full",
      );
      return;
    }
    case "bootstrap-download-loading-state": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute(
            "GET",
            "/v1/bootstrap/bundle/download",
            async (context) => {
              await new Promise((resolve) => setTimeout(resolve, 500));
              await context.route.fulfill({
                status: 200,
                headers: {
                  "content-type": "application/gzip",
                  "content-disposition":
                    'attachment; filename="demo-cluster-bootstrap.tar.gz"',
                },
                body: Buffer.from("bootstrap-archive-bytes"),
              });
            },
          ),
        ],
      });
      await generateBootstrapBundle(page);
      const downloadButton = bundleDownloadButton(page);
      const downloadPromise = downloadButton.click();
      await expect(downloadButton).toHaveText("Preparing download...");
      await expect(downloadButton).toBeDisabled();
      await downloadPromise;
      await expect(downloadButton).toHaveText("Download archive");
      await expect(downloadButton).toBeEnabled();
      return;
    }
    case "bootstrap-prefill-missing-cluster-fields": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.json({
              cluster_name: "",
              namespace: "",
              helm_release_name: "",
            });
          }),
        ],
      });
      await expect(page.getByLabel("Cluster name")).toBeVisible();
      await expect(page.getByLabel("Namespace")).toBeVisible();
      await expect(page.getByLabel("Helm release name")).toBeVisible();
      return;
    }
    case "bootstrap-settings-form-labels": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(page.getByLabel("Cluster name")).toBeVisible();
      await expect(page.getByLabel("Namespace")).toBeVisible();
      await expect(page.getByLabel("Helm release name")).toBeVisible();
      return;
    }
    case "bootstrap-page-structure": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(page.getByRole("main")).toBeVisible();
      await expect(
        page.getByRole("navigation", { name: "Workspace navigation" }),
      ).toBeVisible();
      await expect(
        page.getByRole("heading", { level: 1, name: "Bootstrap bundle" }),
      ).toBeVisible();
      await expect(
        page.getByRole("heading", {
          level: 2,
          name: "Edit the install inputs, generate the bundle, and download the archive.",
        }),
      ).toBeVisible();
      await expect(
        page.getByRole("heading", {
          level: 3,
          name: "Edit the cluster inputs before generating the archive.",
        }),
      ).toBeVisible();
      await expect(bundleArchiveHeading(page)).toHaveText(
        "No bundle generated yet",
      );
      await expect(bundleStatePill(page)).toHaveText("Waiting");
      await expect(
        page.getByText(
          "Generate a bundle to inspect the hosted metadata and download the archive.",
        ),
      ).toBeVisible();
      return;
    }
    case "bootstrap-bundle-panel-waiting": {
      await openSignedInRoute(page, "/bootstrap");
      await expect(bundleArchiveHeading(page)).toHaveText(
        "No bundle generated yet",
      );
      await expect(bundleStatePill(page)).toHaveText("Waiting");
      await expect(
        page.getByText(
          "Generate a bundle to inspect the hosted metadata and download the archive.",
        ),
      ).toBeVisible();
      await expect(bundleDownloadButton(page)).toBeDisabled();
      return;
    }
    case "bootstrap-tab-order-through-form": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page);
      await expect(bundleArchiveHeading(page)).toHaveText(
        "demo-cluster-bootstrap.tar.gz",
      );
      await bootstrapField(page, "clusterName").focus();
      await expect(bootstrapField(page, "clusterName")).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(bootstrapField(page, "namespace")).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(bootstrapField(page, "helmReleaseName")).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(bootstrapSubmitButton(page)).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(bundleDownloadButton(page)).toBeFocused();
      return;
    }
    case "bootstrap-cluster-error-alert": {
      await openSignedInRoute(page, "/bootstrap", {
        overrides: [
          exactRoute("GET", "/v1/clusters/current", async (context) => {
            await context.apiError(500, "Cluster route failed.");
          }),
        ],
      });
      await expect(page.getByRole("alert")).toContainText(
        "Cluster route failed.",
      );
      await expect(page.getByLabel("Cluster name")).toHaveValue("acme-cluster");
      return;
    }
    case "bootstrap-mobile-generate-and-download": {
      await openSignedInRoute(page, "/bootstrap");
      await generateBootstrapBundle(page, { clusterName: "mobile-cluster" });
      await expect(bundleArchiveHeading(page)).toHaveText(
        "mobile-cluster-bootstrap.tar.gz",
      );
      await expect(bundleDownloadButton(page)).toBeEnabled();
      return;
    }
  }

  throw new Error(
    `Unhandled bootstrap scenario template: ${scenario.template}`,
  );
}
