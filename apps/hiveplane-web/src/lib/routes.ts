export const workspaceRoutes = {
  root: "/",
  pricing: "/pricing",
  register: "/register",
  docs: "/docs",
  docsGettingStarted: "/docs/getting-started",
  docsApiReference: "/docs/api-reference",
  login: "/app/login",
  dashboard: "/app/dashboard",
  billingReturn: "/billing/return",
  resources: "/app/resources",
  llm: "/app/llm",
  quotas: "/app/quotas",
  manifests: "/app/manifests",
  bootstrap: "/app/bootstrap",
  approvals: "/app/approvals",
  history: "/app/history",
  audit: "/app/audit",
} as const;

export const legacyWorkspaceRoutes = {
  login: "/login",
  dashboard: "/dashboard",
  resources: "/resources",
  llm: "/llm",
  quotas: "/quotas",
  manifests: "/manifests",
  bootstrap: "/bootstrap",
  approvals: "/approvals",
  history: "/history",
  audit: "/audit",
} as const;

export function withSearchAndHash(
  pathname: string,
  search = window.location.search,
  hash = window.location.hash,
): string {
  return `${pathname}${search}${hash}`;
}

export function redirectLegacyAppPath(
  pathname: string,
  search = window.location.search,
  hash = window.location.hash,
): string | null {
  if (pathname === legacyWorkspaceRoutes.login) {
    return withSearchAndHash(workspaceRoutes.login, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.dashboard) {
    return withSearchAndHash(workspaceRoutes.dashboard, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.llm) {
    return withSearchAndHash(workspaceRoutes.llm, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.quotas) {
    return withSearchAndHash(workspaceRoutes.quotas, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.approvals) {
    return withSearchAndHash(workspaceRoutes.approvals, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.history) {
    return withSearchAndHash(workspaceRoutes.history, search, hash);
  }
  if (pathname === legacyWorkspaceRoutes.audit) {
    return withSearchAndHash(workspaceRoutes.audit, search, hash);
  }
  if (pathname.startsWith(legacyWorkspaceRoutes.resources)) {
    return withSearchAndHash(workspaceRoutes.resources, search, hash);
  }
  if (pathname.startsWith(legacyWorkspaceRoutes.manifests)) {
    return withSearchAndHash(workspaceRoutes.manifests, search, hash);
  }
  if (pathname.startsWith(legacyWorkspaceRoutes.bootstrap)) {
    return withSearchAndHash(workspaceRoutes.bootstrap, search, hash);
  }

  return null;
}
