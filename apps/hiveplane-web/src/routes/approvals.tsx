import { ApprovalPage } from "../features/approvals/ApprovalPage";
import { AppShell } from "../features/layout/AppShell";
import { useAppContext } from "../lib/AppContext";

export function ApprovalsRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Review tasks reported by the cluster that are blocked on human approval."
      pageEyebrow="Approvals"
      pageTitle="Approvals"
    >
      <ApprovalPage companyId={session.company_id} />
    </AppShell>
  );
}
