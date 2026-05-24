import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  clearSession,
  loadCurrentSession,
  signIn,
  signOut,
  type WorkspaceSession,
} from "./session";
import { currentSessionQueryKey, sessionCache } from "./session-cache";

const sessionFixture: WorkspaceSession = {
  user_id: "b26f0a3f-1df5-4c34-8997-17e3fcd5b6d2",
  company_id: "78bfad4f-6f6e-4ef1-bcf1-9cb7c7e2fb1b",
  email: "owner@example.com",
};

beforeEach(() => {
  clearSession();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("session helpers", () => {
  it("boots a cached current session from the hosted api", async () => {
    const fetchSpy = vi.fn().mockResolvedValue(
      new Response(JSON.stringify(sessionFixture), {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );
    vi.stubGlobal("fetch", fetchSpy);

    const session = await loadCurrentSession();
    const cachedSession = sessionCache.get<WorkspaceSession>(
      currentSessionQueryKey,
    );

    expect(session).toEqual(sessionFixture);
    expect(cachedSession).toEqual(sessionFixture);
    expect(fetchSpy).toHaveBeenCalledTimes(1);
  });

  it("treats unauthorized bootstrap responses as signed out", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(
        new Response("unauthorized", {
          status: 401,
          headers: { "content-type": "text/plain" },
        }),
      ),
    );

    await expect(loadCurrentSession()).resolves.toBeNull();
    expect(sessionCache.get(currentSessionQueryKey)).toBeUndefined();
  });

  it("stores sign-in responses and clears them on sign-out", async () => {
    const fetchSpy = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify(sessionFixture), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(null, {
          status: 204,
        }),
      );
    vi.stubGlobal("fetch", fetchSpy);

    await expect(
      signIn({ email: "owner@example.com", password: "secret" }),
    ).resolves.toEqual(sessionFixture);
    expect(sessionCache.get(currentSessionQueryKey)).toEqual(sessionFixture);

    await expect(signOut()).resolves.toBeUndefined();
    expect(sessionCache.get(currentSessionQueryKey)).toBeUndefined();
  });
});
