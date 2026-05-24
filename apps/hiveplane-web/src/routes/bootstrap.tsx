import { AppShell } from "../features/layout/AppShell";
import { BootstrapPage } from "../features/bootstrap/BootstrapPage";
import { useAppContext } from "../lib/AppContext";

export function BootstrapRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Edit bootstrap settings and download the hosted install bundle."
      pageEyebrow="Workspace bootstrap"
      pageTitle="Bootstrap bundle"
    >
      <BootstrapPage companyId={session.company_id} />
    </AppShell>
  );
}
