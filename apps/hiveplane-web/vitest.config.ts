import { defineConfig } from "vitest/config";

process.env.NODE_ENV = "test";

export default defineConfig({
  css: {
    modules: {
      generateScopedName: "[local]",
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.ts", "src/**/*.test.tsx"],
    css: {
      modules: {
        classNameStrategy: "non-scoped",
      },
    },
  },
});
