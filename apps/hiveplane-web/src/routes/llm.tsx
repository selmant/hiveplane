import { LlmCatalogPage } from "../features/llm/LlmCatalogPage";
import { AppShell } from "../features/layout/AppShell";
import { useAppContext } from "../lib/AppContext";

export function LlmRoute() {
  const { session } = useAppContext();
  return (
    <AppShell
      pageDescription="Manage reusable LLM secret references and model profiles for agent configuration."
      pageEyebrow="LLM catalog"
      pageTitle="Secrets and model profiles"
    >
      <LlmCatalogPage companyId={session.company_id} />
    </AppShell>
  );
}
