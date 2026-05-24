import { apiRequest } from "./api";
import {
  fetchWithSessionCache,
  invalidateSessionCache,
  isUnauthorizedError,
  storeSessionCache,
} from "./session-cache";

export interface WorkspaceSession {
  user_id: string;
  company_id: string;
  email: string;
}

export interface LoginCredentials {
  email: string;
  password: string;
}

export interface CompanyRegistration {
  display_name: string;
  slug: string;
  email: string;
  password: string;
}

export async function loadCurrentSession(): Promise<WorkspaceSession | null> {
  try {
    return await fetchWithSessionCache(async () => {
      const session = await apiRequest<WorkspaceSession>("/sessions/current");
      return session;
    });
  } catch (error) {
    invalidateSessionCache();
    if (isUnauthorizedError(error)) {
      return null;
    }
    throw error;
  }
}

export async function signIn(
  credentials: LoginCredentials,
): Promise<WorkspaceSession> {
  const session = await apiRequest<WorkspaceSession>("/sessions", {
    method: "POST",
    body: credentials,
  });
  storeSessionCache(session);
  return session;
}

export async function registerCompany(
  input: CompanyRegistration,
): Promise<WorkspaceSession> {
  const session = await apiRequest<WorkspaceSession>("/companies", {
    method: "POST",
    body: input,
  });
  storeSessionCache(session);
  return session;
}

export async function signOut(): Promise<void> {
  await apiRequest<void>("/sessions/current", { method: "DELETE" });
  invalidateSessionCache();
}

export function clearSession(): void {
  invalidateSessionCache();
}
