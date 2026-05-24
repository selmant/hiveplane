import { afterEach } from "vitest";

afterEach(() => {
  document.body.innerHTML = "";
});

// React 19 test environments expect this flag for act() support.
(
  globalThis as typeof globalThis & {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;
