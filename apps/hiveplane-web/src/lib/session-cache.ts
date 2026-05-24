import { ApiError } from "./api";

export const currentSessionQueryKey = "current-session";

export interface QueryCacheEntry<T> {
  value: T;
  storedAt: number;
}

export class SessionCache {
  private readonly cache = new Map<string, QueryCacheEntry<unknown>>();

  async fetch<T>(key: string, loader: () => Promise<T>): Promise<T> {
    const cached = this.cache.get(key);
    if (cached) {
      return cached.value as T;
    }

    const value = await loader();
    this.cache.set(key, { value, storedAt: Date.now() });
    return value;
  }

  set<T>(key: string, value: T): void {
    this.cache.set(key, { value, storedAt: Date.now() });
  }

  get<T>(key: string): T | undefined {
    return this.cache.get(key)?.value as T | undefined;
  }

  clear(key?: string): void {
    if (key) {
      this.cache.delete(key);
      return;
    }
    this.cache.clear();
  }

  async refetch<T>(key: string, loader: () => Promise<T>): Promise<T> {
    this.cache.delete(key);
    return this.fetch(key, loader);
  }
}

export const sessionCache = new SessionCache();

export function isUnauthorizedError(error: unknown): boolean {
  return error instanceof ApiError && error.status === 401;
}

export async function fetchWithSessionCache<T>(
  loader: () => Promise<T>,
): Promise<T> {
  return sessionCache.fetch(currentSessionQueryKey, loader);
}

export function invalidateSessionCache(): void {
  sessionCache.clear(currentSessionQueryKey);
}

export function storeSessionCache<T>(value: T): void {
  sessionCache.set(currentSessionQueryKey, value);
}
