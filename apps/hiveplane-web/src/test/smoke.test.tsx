import { afterEach, expect, it, vi } from "vitest";
import { act } from "react";

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.innerHTML = "";
});

describe("workspace shell", () => {
  it("mounts through the browser entry point", async () => {
    document.body.innerHTML = '<div id="root"></div>';
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(
        new Response("unauthorized", {
          status: 401,
          headers: { "content-type": "text/plain" },
        }),
      ),
    );

    await act(async () => {
      await import("../main");
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    expect(document.querySelector("h1")?.textContent).toContain(
      "public front door",
    );
  });
});
