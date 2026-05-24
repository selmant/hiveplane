import { AppShell } from "../features/layout/AppShell";
import { QuotaPage } from "../features/quotas/QuotaPage";
import { useAppContext } from "../lib/AppContext";

export function QuotasRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Inspect Agent runtime state and update budget settings from the browser."
      pageEyebrow="Quotas"
      pageTitle="Agent quotas"
    >
      <QuotaPage companyId={session.company_id} />
    </AppShell>
  );
}
