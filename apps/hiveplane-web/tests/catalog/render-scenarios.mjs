import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import {
  allScenarios,
  scenarioCounts,
  scenarioDomains,
  scenariosForDomain,
  tierDescriptions,
} from "./scenarios.mjs";

const repoRoot = new URL("../../../../", import.meta.url);
const scenariosRoot = new URL("scenarios/", repoRoot);

function formatProject(project) {
  return project ?? "catalog-only";
}

function formatScenarioSection(scenario) {
  const lines = [
    `## \`${scenario.id}\``,
    "",
    `- Title: ${scenario.title}`,
    `- Tier: \`${scenario.tier}\``,
    `- Project: \`${formatProject(scenario.project)}\``,
    `- Route: \`${scenario.route}\``,
    `- Viewport: \`${scenario.viewport}\``,
    `- Mockable: \`${scenario.mockable}\``,
  ];

  if (scenario.kind) {
    lines.push(`- Resource kind: \`${scenario.kind}\``);
  }

  lines.push(`- Tags: ${scenario.tags.map((tag) => `\`${tag}\``).join(", ")}`);
  lines.push("- Preconditions:");
  lines.push(...scenario.preconditions.map((item) => `  - ${item}`));
  lines.push("- Steps:");
  lines.push(...scenario.steps.map((item, index) => `  ${index + 1}. ${item}`));
  lines.push(`- Expected result: ${scenario.expectedResult}`);
  lines.push(`- Edge/failure condition: ${scenario.edgeCondition}`);
  lines.push("");

  return lines.join("\n");
}

function renderDomainFile(domainInfo) {
  const scenarios = scenariosForDomain(domainInfo.domain).sort((left, right) =>
    left.id.localeCompare(right.id),
  );
  const executable = scenarios.filter((scenario) => scenario.project !== null);
  const catalogOnly = scenarios.length - executable.length;

  return [
    `# ${domainInfo.title}`,
    "",
    "_Generated from `apps/hiveplane-web/tests/catalog/scenarios.mjs`._",
    "",
    domainInfo.summary,
    "",
    `- Total scenarios: ${scenarios.length}`,
    `- Executable Playwright scenarios: ${executable.length}`,
    `- Catalog-only scenarios: ${catalogOnly}`,
    "",
    ...scenarios.map(formatScenarioSection),
  ].join("\n");
}

function renderIndexFile() {
  const counts = scenarioCounts();
  const domainRows = scenarioDomains.map((domainInfo) => {
    const scenarios = scenariosForDomain(domainInfo.domain);
    const executable = scenarios.filter(
      (scenario) => scenario.project !== null,
    ).length;
    const catalogOnly = scenarios.length - executable;

    return `| [${domainInfo.title}](./${domainInfo.file}) | ${scenarios.length} | ${executable} | ${catalogOnly} | ${domainInfo.summary} |`;
  });

  const tierLines = Object.entries(tierDescriptions).map(
    ([tier, description]) => {
      const count = counts.byTier[tier] ?? 0;
      return `- \`${tier}\`: ${count} scenarios. ${description}`;
    },
  );

  const projectLines = Object.entries(counts.byProject)
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([project, count]) => `- \`${project}\`: ${count} scenarios`);

  return [
    "# Playwright Scenario Catalog",
    "",
    "_Generated from `apps/hiveplane-web/tests/catalog/scenarios.mjs`._",
    "",
    `This catalog currently tracks **${allScenarios.length}** scenarios across the mocked-browser matrix, the hosted demo smoke pack, and catalog-only future coverage.`,
    "",
    "## Tier Summary",
    "",
    ...tierLines,
    "",
    "## Execution Split",
    "",
    ...projectLines,
    "",
    "## Domain Files",
    "",
    "| Domain | Total | Executable | Catalog-only | Summary |",
    "| --- | ---: | ---: | ---: | --- |",
    ...domainRows,
    "",
  ].join("\n");
}

await mkdir(scenariosRoot, { recursive: true });

await writeFile(new URL("index.md", scenariosRoot), renderIndexFile(), "utf8");

for (const domainInfo of scenarioDomains) {
  await writeFile(
    new URL(domainInfo.file, scenariosRoot),
    renderDomainFile(domainInfo),
    "utf8",
  );
}

const renderedPath = fileURLToPath(scenariosRoot);
process.stdout.write(`Rendered scenario catalog to ${renderedPath}\n`);
