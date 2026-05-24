import { AppShell } from "../features/layout/AppShell";
import { ManifestPreviewPage } from "../features/manifest/ManifestPreviewPage";
import { useAppContext } from "../lib/AppContext";

export function ManifestsRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Render and download YAML from the hosted manifest route."
      pageEyebrow="Workspace manifests"
      pageTitle="Manifest preview"
    >
      <ManifestPreviewPage companyId={session.company_id} />
    </AppShell>
  );
}
