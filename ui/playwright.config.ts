import { defineConfig } from "@playwright/test";

const fakeHelperPort = 48620;

export default defineConfig({
  testDir: "tests",
  testMatch: "**/*.e2e.ts",
  workers: 1,
  // The tests look at what happens, not at how fast. A busy PC or a runner of GitHub can take several seconds for a step.
  timeout: 60_000,
  expect: { timeout: 15_000 },
  use: { contextOptions: { reducedMotion: "reduce" } },
  projects: [
    {
      name: "fake-helper",
      testIgnore: "realHelper/**",
      use: { baseURL: `http://127.0.0.1:${fakeHelperPort}`, viewport: { width: 390, height: 844 } },
    },
    {
      // Each test starts a helper of its own.
      name: "real-helper",
      testDir: "tests/realHelper",
      use: { viewport: { width: 1440, height: 900 } },
    },
  ],
  webServer: { command: `pnpm build && pnpm fake-helper ${fakeHelperPort}`, port: fakeHelperPort },
});
