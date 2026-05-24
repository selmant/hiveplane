import { AppShell } from "../features/layout/AppShell";
import { HistoryPage } from "../features/history/HistoryPage";
import { useAppContext } from "../lib/AppContext";

export function HistoryRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Inspect recent task summaries and task-scoped execution history."
      pageEyebrow="Hiveplane company workspace"
      pageTitle="History"
    >
      <HistoryPage companyId={session.company_id} />
    </AppShell>
  );
}
