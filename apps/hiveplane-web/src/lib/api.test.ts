import { afterEach, describe, expect, it, vi } from "vitest";

import { apiFetch, apiRequest, buildApiUrl } from "./api";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("apiRequest", () => {
  it("prefixes relative paths and sends cookie-backed JSON requests", async () => {
    const fetchSpy = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );
    vi.stubGlobal("fetch", fetchSpy);

    const response = await apiRequest<{ ok: boolean }>("/sessions", {
      method: "POST",
      body: { email: "owner@example.com" },
    });

    expect(response).toEqual({ ok: true });
    expect(fetchSpy).toHaveBeenCalledWith(
      "/v1/sessions",
      expect.objectContaining({
        credentials: "include",
        method: "POST",
      }),
    );
  });

  it("throws a structured ApiError for non-2xx responses", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ message: "Invalid session" }), {
          status: 401,
          headers: { "content-type": "application/json" },
        }),
      ),
    );

    await expect(apiRequest("/sessions/current")).rejects.toMatchObject({
      name: "ApiError",
      status: 401,
      message: "Invalid session",
    });
  });
});

describe("apiFetch", () => {
  it("returns the raw response for binary downloads", async () => {
    const fetchSpy = vi.fn().mockResolvedValue(
      new Response("archive-bytes", {
        status: 200,
      }),
    );
    vi.stubGlobal("fetch", fetchSpy);

    const response = await apiFetch("/bootstrap/bundle/download");

    expect(response.status).toBe(200);
    expect(fetchSpy).toHaveBeenCalledWith(
      "/v1/bootstrap/bundle/download",
      expect.objectContaining({
        credentials: "include",
      }),
    );
  });
});

describe("buildApiUrl", () => {
  it("keeps fully-qualified urls intact", () => {
    expect(buildApiUrl("https://example.com/v1/sessions")).toBe(
      "https://example.com/v1/sessions",
    );
  });
});
