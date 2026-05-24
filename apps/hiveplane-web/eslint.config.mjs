import { fileURLToPath } from "node:url";

import js from "@eslint/js";
import globals from "globals";
import prettier from "eslint-config-prettier";
import playwright from "eslint-plugin-playwright";
import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

const tsconfigRootDir = fileURLToPath(new URL(".", import.meta.url));
const typedFiles = [
  "src/**/*.ts",
  "src/**/*.tsx",
  "tests/**/*.ts",
  "vite.config.ts",
  "vitest.config.ts",
  "playwright.config.ts",
];
const [, tsEslintRecommended, tsRecommendedTypeChecked] =
  tseslint.configs.recommendedTypeChecked;

export default [
  {
    ignores: ["dist", "node_modules", "test-results", "playwright-report"],
  },
  {
    files: ["tests/catalog/**/*.mjs"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
      globals: {
        ...globals.node,
      },
    },
    rules: {
      ...js.configs.recommended.rules,
    },
  },
  {
    files: typedFiles,
    languageOptions: {
      ...tseslint.configs.recommendedTypeChecked[0].languageOptions,
      globals: {
        ...globals.browser,
        ...globals.node,
      },
      parserOptions: {
        ecmaFeatures: {
          jsx: true,
        },
        project: ["./tsconfig.json", "./tsconfig.tools.json"],
        tsconfigRootDir,
      },
    },
    plugins: {
      ...tseslint.configs.recommendedTypeChecked[0].plugins,
    },
    rules: {
      ...js.configs.recommended.rules,
      ...tsEslintRecommended.rules,
      ...tsRecommendedTypeChecked.rules,
      "no-unused-vars": "off",
      "@typescript-eslint/no-unused-vars": "error",
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-misused-promises": "error",
      "@typescript-eslint/consistent-type-imports": "error",
      "@typescript-eslint/no-unnecessary-type-assertion": "error",
    },
  },
  {
    files: ["src/**/*.ts", "src/**/*.tsx"],
    plugins: {
      ...reactHooks.configs.flat.recommended.plugins,
    },
    rules: {
      ...reactHooks.configs.flat.recommended.rules,
    },
  },
  {
    files: ["tests/**/*.spec.ts"],
    languageOptions: {
      ...playwright.configs["flat/recommended"].languageOptions,
    },
    plugins: {
      ...playwright.configs["flat/recommended"].plugins,
    },
    rules: {
      ...playwright.configs["flat/recommended"].rules,
    },
  },
  prettier,
];
