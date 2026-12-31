import path from "node:path";
import comments from "@eslint-community/eslint-plugin-eslint-comments";
import js from "@eslint/js";
import prettier from "eslint-config-prettier";
import svelte from "eslint-plugin-svelte";
import { defineConfig, includeIgnoreFile } from "eslint/config";
import globals from "globals";
import ts from "typescript-eslint";

const gitignorePath = path.resolve(import.meta.dirname, ".gitignore");

export default defineConfig(
  includeIgnoreFile(gitignorePath),
  js.configs.recommended,
  ts.configs.recommended,
  svelte.configs.recommended,
  prettier,
  svelte.configs.prettier,
  {
    languageOptions: { globals: { ...globals.browser, ...globals.node } },
    rules: {
      // TypeScript already catches undefined variables, and this rule gives false positives on TS types.
      // See https://typescript-eslint.io/troubleshooting/faqs/eslint/#i-get-errors-from-the-no-undef-rule-about-global-variables-not-being-defined-even-though-there-are-no-typescript-errors
      "no-undef": "off",
    },
  },
  {
    // Type-aware linting for everything TypeScript, including Svelte components
    files: ["**/*.ts", "**/*.svelte", "**/*.svelte.ts", "**/*.svelte.js"],
    languageOptions: {
      parserOptions: {
        projectService: true,
        extraFileExtensions: [".svelte"],
        parser: ts.parser,
      },
    },
    rules: {
      // A forgotten await fails silently: the error is lost and the request carries on.
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-misused-promises": "error",
      // A switch over a union must handle every member, so adding a new one flags every switch to update.
      "@typescript-eslint/switch-exhaustiveness-check": "error",
    },
  },
  {
    rules: {
      // A <button> with no type submits its form, which is rarely what you want.
      "svelte/button-has-type": "error",
      // The Svelte preset turns off prefer-const in components because of $props(); this is the runes-aware version.
      "svelte/prefer-const": "error",
      eqeqeq: "error",
      "no-console": ["error", { allow: ["warn", "error"] }],
      "@typescript-eslint/no-non-null-assertion": "error",
    },
  },
  {
    // Windows Script Host runs these. Its JavaScript has no `catch` without a name.
    files: ["packaging/windows/*.js"],
    rules: { "@typescript-eslint/no-unused-vars": ["error", { caughtErrors: "none" }] },
  },
  {
    linterOptions: { reportUnusedDisableDirectives: "error" },
    plugins: { "eslint-comments": comments },
    rules: {
      // An eslint-disable comment ends with its reason: `-- why this line is an exception`.
      "eslint-comments/require-description": "error",
      // Limits on size and branching.
      complexity: ["error", 15],
      "max-depth": ["error", 3],
      "max-params": ["error", 4],
      "max-lines": ["error", 600],
    },
  }
);
