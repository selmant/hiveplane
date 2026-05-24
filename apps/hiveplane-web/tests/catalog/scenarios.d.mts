import type { ManagedResourceKindName } from "../../src/features/resources/resourceQueries";

export type ScenarioDomain =
  | "auth"
  | "dashboard"
  | "resources"
  | "bootstrap"
  | "quotas"
  | "history"
  | "audit"
  | "cross-cutting";

export type ScenarioProject = "mocked-chromium" | "demo-chromium" | null;
export type ScenarioViewport = "desktop" | "mobile";
export type ScenarioParamValue =
  | string
  | number
  | boolean
  | null
  | readonly string[];
export type ScenarioParams = Record<string, ScenarioParamValue>;

export interface BaseScenario<
  D extends ScenarioDomain = ScenarioDomain,
  P extends ScenarioProject = ScenarioProject,
> {
  id: string;
  title: string;
  domain: D;
  tier: string;
  tags: string[];
  route: string;
  viewport: ScenarioViewport;
  template: string;
  params: ScenarioParams;
  preconditions: string[];
  steps: string[];
  expectedResult: string;
  edgeCondition: string;
  project: P;
  mockable: boolean;
  kind: ManagedResourceKindName | null;
}

export type MockScenario<D extends ScenarioDomain = ScenarioDomain> =
  D extends ScenarioDomain ? BaseScenario<D, "mocked-chromium"> : never;

export type DemoScenario<D extends ScenarioDomain = ScenarioDomain> =
  D extends ScenarioDomain ? BaseScenario<D, "demo-chromium"> : never;

export type CatalogScenario<D extends ScenarioDomain = ScenarioDomain> =
  D extends ScenarioDomain ? BaseScenario<D, null> : never;

export type AnyScenario = MockScenario | DemoScenario | CatalogScenario;

export interface ScenarioDomainInfo {
  domain: ScenarioDomain;
  title: string;
  file: string;
  summary: string;
}

export interface ResourceKindInfo {
  kind: ManagedResourceKindName;
  label: string;
  singular: string;
  collectionRoute: string;
  createRoute: string;
  editRoute: string;
  manifestRoute: string;
}

export interface ScenarioCounts {
  total: number;
  byDomain: Record<string, number>;
  byTier: Record<string, number>;
  byProject: Record<string, number>;
}

export const tierDescriptions: Record<string, string>;
export const scenarioDomains: ScenarioDomainInfo[];
export const resourceKinds: ResourceKindInfo[];
export const allScenarios: AnyScenario[];

export function scenariosForDomain(domain: ScenarioDomain): AnyScenario[];
export function executableScenariosForProject(
  project: Exclude<ScenarioProject, null>,
): Array<MockScenario | DemoScenario>;
export function scenarioCounts(): ScenarioCounts;
