import { AppShell } from "../features/layout/AppShell";
import { AuditPage } from "../features/audit/AuditPage";
import { useAppContext } from "../lib/AppContext";

export function AuditRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Review hosted audit events and filter by actor or target."
      pageEyebrow="Hiveplane company workspace"
      pageTitle="Audit log"
    >
      <AuditPage companyId={session.company_id} />
    </AppShell>
  );
}
