import { expect, test } from "@playwright/test";

import { installWorkspaceApiMock, signInWithUi } from "./helpers";

test.describe("bootstrap bundle and manifest preview", () => {
  test("generates a bootstrap bundle and downloads rendered YAML", async ({
    page,
  }) => {
    await installWorkspaceApiMock(page);

    await page.goto("/login");
    await signInWithUi(page);

    await page.goto("/bootstrap");
    await expect(
      page.getByRole("heading", { name: "Bootstrap bundle" }),
    ).toBeVisible();

    await page.getByLabel("Cluster name").fill("demo-cluster");
    await page.getByLabel("Namespace").fill("hiveplane-system");
    await page.getByLabel("Helm release name").fill("hiveplane-demo");

    await page.getByRole("button", { name: "Generate bundle" }).click();
    await expect(
      page.getByText("Generated demo-cluster-bootstrap.tar.gz."),
    ).toBeVisible();
    await expect(page.getByText("Download path")).toBeVisible();

    const bundleDownload = page.waitForEvent("download");
    await page.getByRole("button", { name: "Download archive" }).click();
    expect((await bundleDownload).suggestedFilename()).toBe(
      "demo-cluster-bootstrap.tar.gz",
    );

    await page.goto(
      "/manifests?kind=Agent&namespace=default&name=assistant-agent",
    );
    await expect(
      page.getByRole("heading", { name: "Manifest preview" }),
    ).toBeVisible();
    await expect(page.getByText("Agent default/assistant-agent")).toBeVisible();
    await expect(page.getByText("fieldCount: 1")).toBeVisible();

    const yamlDownload = page.waitForEvent("download");
    await page.getByRole("button", { name: "Download YAML" }).click();
    expect((await yamlDownload).suggestedFilename()).toBe(
      "agent-default-assistant-agent.yaml",
    );
  });
});
