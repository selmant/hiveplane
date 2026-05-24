import { AppShell } from "../features/layout/AppShell";
import { DashboardPage } from "../features/dashboard/DashboardPage";
import { useAppContext } from "../lib/AppContext";

export function DashboardRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Track the owner company, connected cluster, and the latest operational signals."
      pageEyebrow="Workspace overview"
      pageTitle="Control plane dashboard"
    >
      <DashboardPage session={session} />
    </AppShell>
  );
}
