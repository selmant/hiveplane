import { expect, type Page } from "@playwright/test";
import type { MockScenario } from "../../catalog/scenarios.mjs";

import { signInWithUi } from "../../helpers";
import {
  expectShellNavigation,
  openSignedInRoute,
  openSignedOutRoute,
} from "../mock-runtime";
import {
  exactRoute,
  readBooleanParam,
  readExactStringParam,
  readStringParam,
} from "./shared";

interface SubmittedLoginCredentials {
  email: string;
  password: string;
}

function deferredPromise() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });

  return { promise, resolve };
}

function shellEmail(page: Page, email: string) {
  return page.locator("header").getByText(email, { exact: true });
}

export async function executeAuthScenario(
  page: Page,
  scenario: MockScenario<"auth">,
): Promise<void> {
  switch (scenario.template) {
    case "auth-login-success": {
      const state = await openSignedOutRoute(page, "/login");
      await signInWithUi(page);
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      await expect(shellEmail(page, state.session.email)).toBeVisible();
      await expectShellNavigation(page);
      return;
    }
    case "auth-login-validation": {
      const field = readExactStringParam(scenario.params, "field", [
        "email",
        "password",
      ] as const);
      await openSignedOutRoute(page, "/login");
      if (field === "email") {
        await page.getByLabel("Email").fill("");
      } else {
        await page.getByLabel("Email").fill("owner@example.com");
      }
      await page.getByRole("button", { name: "Sign in" }).click();
      await expect(page.getByRole("alert")).toHaveText(
        field === "email"
          ? "Enter a valid email address."
          : "Enter your password.",
      );
      return;
    }
    case "auth-login-normalize-email": {
      const state = await openSignedOutRoute(page, "/login");
      await signInWithUi(page, { email: "OWNER@EXAMPLE.COM" });
      await expect(shellEmail(page, state.session.email)).toBeVisible();
      return;
    }
    case "auth-login-redirect-authenticated": {
      await openSignedInRoute(page, "/login");
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-protected-route-redirect": {
      await openSignedOutRoute(page, readStringParam(scenario.params, "route"));
      await expect(page).toHaveURL(/\/login$/);
      await expect(
        page.getByRole("heading", {
          name: "Sign in to your company control plane.",
        }),
      ).toBeVisible();
      return;
    }
    case "auth-session-refresh": {
      const state = await openSignedOutRoute(page, "/login");
      await signInWithUi(page);
      await page.reload();
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(shellEmail(page, state.session.email)).toBeVisible();
      return;
    }
    case "auth-login-server-error": {
      await openSignedOutRoute(page, "/login", {
        overrides: [
          exactRoute("POST", "/v1/sessions", async (context) => {
            await context.apiError(401, "Invalid email or password.");
          }),
        ],
      });
      await page.getByLabel("Email").fill("owner@example.com");
      await page.getByLabel("Password").fill("wrong-password");
      await page.getByRole("button", { name: "Sign in" }).click();
      await expect(page.getByRole("alert")).toHaveText(
        "Invalid email or password.",
      );
      return;
    }
    case "auth-boot-error": {
      await openSignedOutRoute(page, "/", {
        overrides: [
          exactRoute("GET", "/v1/sessions/current", async (context) => {
            await context.apiError(500, "Hosted session bootstrap failed.");
          }),
        ],
      });
      await expect(page).toHaveURL(/\/$/);
      await expect(
        page.getByRole("heading", {
          name: /A public front door for teams that need operational calm/i,
        }),
      ).toBeVisible();
      return;
    }
    case "auth-keyboard-submit": {
      await openSignedOutRoute(page, "/login");
      await page.getByLabel("Email").fill("owner@example.com");
      await page.getByLabel("Password").fill("any-password");
      await page.getByLabel("Password").press("Enter");
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-login-credential-payload": {
      let submittedCredentials: SubmittedLoginCredentials | null = null;
      await openSignedOutRoute(page, "/login", {
        overrides: [
          exactRoute("POST", "/v1/sessions", async (context) => {
            submittedCredentials =
              context.request.postDataJSON() as SubmittedLoginCredentials;
            context.state.session = {
              ...context.state.session,
              email: submittedCredentials.email,
            };
            await context.json(context.state.session);
          }),
        ],
      });
      await signInWithUi(page, {
        email: readStringParam(scenario.params, "email"),
        password: readStringParam(scenario.params, "password"),
      });
      expect(submittedCredentials).toEqual({
        email: readStringParam(scenario.params, "expectedEmail"),
        password: readStringParam(scenario.params, "expectedPassword"),
      });
      await expect(
        shellEmail(page, readStringParam(scenario.params, "expectedEmail")),
      ).toBeVisible();
      return;
    }
    case "auth-long-email": {
      await openSignedOutRoute(page, "/login");
      const longEmail = `${"a".repeat(188)}@example.com`;
      await signInWithUi(page, { email: longEmail });
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-special-chars-email": {
      await openSignedOutRoute(page, "/login");
      await signInWithUi(page, { email: "owner+test@example.com" });
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-empty-form-submit": {
      await openSignedOutRoute(page, "/login");
      await page.getByRole("button", { name: "Sign in" }).click();
      await expect(page.getByRole("alert")).toHaveText(
        "Enter a valid email address.",
      );
      return;
    }
    case "auth-password-field-type": {
      await openSignedOutRoute(page, "/login");
      await expect(page.getByLabel("Password")).toHaveAttribute(
        "type",
        "password",
      );
      return;
    }
    case "auth-form-autocomplete-attributes": {
      await openSignedOutRoute(page, "/login");
      await expect(page.getByLabel("Email")).toHaveAttribute(
        "autocomplete",
        "email",
      );
      await expect(page.getByLabel("Password")).toHaveAttribute(
        "autocomplete",
        "current-password",
      );
      return;
    }
    case "auth-sign-in-button-disabled-during-submit": {
      const gate = deferredPromise();
      await openSignedOutRoute(page, "/login", {
        overrides: [
          exactRoute("POST", "/v1/sessions", async (context) => {
            await gate.promise;
            await context.json({
              user_id: "u1",
              company_id: "c1",
              email: "owner@example.com",
            });
          }),
        ],
      });
      await page.getByLabel("Email").fill("owner@example.com");
      await page.getByLabel("Password").fill("any-password");
      const signInButton = page.locator(".auth-form .primary-button");
      await signInButton.dispatchEvent("click");
      await expect(signInButton).toBeDisabled();
      gate.resolve();
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-network-abort-sign-in": {
      await openSignedOutRoute(page, "/login", {
        overrides: [
          exactRoute("POST", "/v1/sessions", async (context) => {
            await context.route.abort("connectionfailed");
          }),
        ],
      });
      await page.getByLabel("Email").fill("owner@example.com");
      await page.getByLabel("Password").fill("any-password");
      await page.getByRole("button", { name: "Sign in" }).click();
      await expect(page.getByRole("alert")).toBeVisible();
      return;
    }
    case "auth-form-aria-labels": {
      await openSignedOutRoute(page, "/login");
      await expect(
        page.getByRole("heading", {
          name: "Sign in to your company control plane.",
        }),
      ).toBeVisible();
      await expect(page.getByLabel("Email")).toBeVisible();
      await expect(page.getByLabel("Password")).toBeVisible();
      return;
    }
    case "auth-sign-in-then-navigate-away": {
      await openSignedOutRoute(page, "/login");
      await signInWithUi(page);
      await expect(page).toHaveURL(/\/dashboard$/);
      await page.goto("/resources");
      await expect(page).toHaveURL(/\/resources$/);
      return;
    }
    case "auth-double-sign-in-click": {
      const gate = deferredPromise();
      await openSignedOutRoute(page, "/login", {
        overrides: [
          exactRoute("POST", "/v1/sessions", async (context) => {
            await gate.promise;
            await context.json({
              user_id: "u1",
              company_id: "c1",
              email: "owner@example.com",
            });
          }),
        ],
      });
      await page.getByLabel("Email").fill("owner@example.com");
      await page.getByLabel("Password").fill("any-password");
      const button = page.getByRole("button", { name: "Sign in" });
      await button.evaluate((element) => {
        (element as HTMLButtonElement).click();
        (element as HTMLButtonElement).click();
      });
      gate.resolve();
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-redirect-preserves-session-email": {
      const state = await openSignedOutRoute(page, "/login");
      await signInWithUi(page);
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(shellEmail(page, state.session.email)).toBeVisible();
      return;
    }
    case "auth-sign-out-then-protected-route": {
      await openSignedInRoute(page, "/dashboard");
      await page.getByRole("button", { name: "Sign out" }).click();
      await expect(page).toHaveURL(/\/login$/);
      await page.goto("/resources");
      await expect(page).toHaveURL(/\/login$/);
      await expect(
        page.getByRole("heading", {
          name: "Sign in to your company control plane.",
        }),
      ).toBeVisible();
      return;
    }
    case "auth-rapid-sign-in-out": {
      await openSignedOutRoute(page, "/login");
      await signInWithUi(page);
      await expect(page).toHaveURL(/\/dashboard$/);
      await page.getByRole("button", { name: "Sign out" }).click();
      await expect(page).toHaveURL(/\/login$/);
      await signInWithUi(page);
      await expect(page).toHaveURL(/\/dashboard$/);
      await expect(
        page.getByRole("heading", { name: "Control plane dashboard" }),
      ).toBeVisible();
      return;
    }
    case "auth-sign-out": {
      const deleteFails = readBooleanParam(scenario.params, "deleteFails");
      await openSignedInRoute(page, "/dashboard", {
        overrides: deleteFails
          ? [
              exactRoute("DELETE", "/v1/sessions/current", async (context) => {
                await context.text("logout failed", 500);
              }),
            ]
          : [],
      });
      await page.getByRole("button", { name: "Sign out" }).click();
      await expect(page).toHaveURL(/\/login$/);
      await expect(
        page.getByRole("heading", {
          name: "Sign in to your company control plane.",
        }),
      ).toBeVisible();
      return;
    }
  }

  throw new Error(`Unhandled auth scenario template: ${scenario.template}`);
}
