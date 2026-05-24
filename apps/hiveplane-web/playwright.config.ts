import { defineConfig, devices } from "@playwright/test";

const DEFAULT_PORT = 4173;
const PORT_SOURCE_ENV = "PLAYWRIGHT_WEB_PORT_SOURCE";

function readConfiguredPort(): number | null {
  const value = process.env.PLAYWRIGHT_WEB_PORT;
  if (!value) {
    return null;
  }

  const parsed = Number.parseInt(value, 10);
  if (!Number.isInteger(parsed) || parsed < 1 || parsed > 65_535) {
    throw new Error(`Invalid PLAYWRIGHT_WEB_PORT: ${value}`);
  }

  return parsed;
}

function resolvePort(): { port: number; explicit: boolean } {
  const configuredPort = readConfiguredPort();
  if (configuredPort !== null) {
    process.env[PORT_SOURCE_ENV] = "explicit";
    return {
      port: configuredPort,
      explicit: true,
    };
  }

  const autoPort = process.env.CI
    ? DEFAULT_PORT
    : 41_000 + (process.pid % 20_000);
  process.env.PLAYWRIGHT_WEB_PORT = String(autoPort);
  process.env[PORT_SOURCE_ENV] = process.env.CI ? "ci-default" : "auto";
  return {
    port: autoPort,
    explicit: false,
  };
}

const RESOLVED_PORT = resolvePort();
const PORT = RESOLVED_PORT.port;
const BASE_URL = `http://127.0.0.1:${PORT}`;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  timeout: 45_000,
  expect: {
    timeout: 5_000,
  },
  reporter: process.env.CI ? "github" : "line",
  use: {
    baseURL: BASE_URL,
    trace: "on-first-retry",
    screenshot: "only-on-failure",
    launchOptions: {
      executablePath: "/usr/bin/google-chrome-stable",
    },
  },
  webServer: {
    command: `npm run dev -- --host 127.0.0.1 --port ${PORT}`,
    url: BASE_URL,
    reuseExistingServer: RESOLVED_PORT.explicit && !process.env.CI,
    timeout: 120_000,
  },
  projects: [
    {
      name: "mocked-chromium",
      testIgnore: ["**/demo/**/*.spec.ts", "**/hosted/**/*.spec.ts"],
      use: {
        ...devices["Desktop Chrome"],
      },
    },
    {
      name: "demo-chromium",
      testMatch: ["**/demo/**/*.spec.ts"],
      timeout: 300_000,
      use: {
        ...devices["Desktop Chrome"],
      },
    },
    {
      name: "hosted-runtime-chromium",
      testMatch: ["**/hosted/**/*.spec.ts"],
      timeout: 300_000,
      use: {
        ...devices["Desktop Chrome"],
      },
    },
  ],
});
