export {
  tierDescriptions,
  scenarioDomains,
  resourceKinds,
} from "./scenarios/shared.mjs";
export { authScenarios } from "./scenarios/auth.mjs";
export { dashboardScenarios } from "./scenarios/dashboard.mjs";
export { resourceScenarios } from "./scenarios/resources.mjs";
export { bootstrapScenarios } from "./scenarios/bootstrap.mjs";
export { quotaScenarios } from "./scenarios/quotas.mjs";
export { historyScenarios } from "./scenarios/history.mjs";
export { auditScenarios } from "./scenarios/audit.mjs";
export { crossCuttingScenarios } from "./scenarios/cross-cutting.mjs";
export { demoScenarios } from "./scenarios/demo.mjs";

import { authScenarios } from "./scenarios/auth.mjs";
import { dashboardScenarios } from "./scenarios/dashboard.mjs";
import { resourceScenarios } from "./scenarios/resources.mjs";
import { bootstrapScenarios } from "./scenarios/bootstrap.mjs";
import { quotaScenarios } from "./scenarios/quotas.mjs";
import { historyScenarios } from "./scenarios/history.mjs";
import { auditScenarios } from "./scenarios/audit.mjs";
import { crossCuttingScenarios } from "./scenarios/cross-cutting.mjs";
import { demoScenarios } from "./scenarios/demo.mjs";

export const allScenarios = [
  ...authScenarios,
  ...dashboardScenarios,
  ...resourceScenarios,
  ...bootstrapScenarios,
  ...quotaScenarios,
  ...historyScenarios,
  ...auditScenarios,
  ...crossCuttingScenarios,
  ...demoScenarios,
];

export function scenariosForDomain(domain) {
  return allScenarios.filter((scenario) => scenario.domain === domain);
}

export function executableScenariosForProject(project) {
  return allScenarios.filter((scenario) => scenario.project === project);
}

export function scenarioCounts() {
  const byDomain = new Map();
  const byTier = new Map();
  const byProject = new Map();

  for (const scenario of allScenarios) {
    byDomain.set(scenario.domain, (byDomain.get(scenario.domain) ?? 0) + 1);
    byTier.set(scenario.tier, (byTier.get(scenario.tier) ?? 0) + 1);
    const projectKey = scenario.project ?? "catalog-only";
    byProject.set(projectKey, (byProject.get(projectKey) ?? 0) + 1);
  }

  return {
    total: allScenarios.length,
    byDomain: Object.fromEntries(byDomain),
    byTier: Object.fromEntries(byTier),
    byProject: Object.fromEntries(byProject),
  };
}
