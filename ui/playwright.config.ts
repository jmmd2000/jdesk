import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests",
  testMatch: "**/*.e2e.ts",
  globalSetup: "./tests/buildInterface.ts",
  fullyParallel: true,
  // A PC has other work to do. A runner of GitHub has not, so each of its processors gets a worker.
  workers: process.env.CI ? "100%" : 4,
  // The tests look at what happens, not at how fast. A busy PC or a runner of GitHub can take several seconds for a step.
  timeout: 60_000,
  expect: { timeout: 15_000 },
  use: { contextOptions: { reducedMotion: "reduce" } },
  projects: [
    {
      name: "fake-helper",
      testIgnore: "realHelper/**",
      use: { viewport: { width: 390, height: 844 } },
    },
    {
      name: "real-helper",
      testDir: "tests/realHelper",
      use: { viewport: { width: 1440, height: 900 } },
    },
  ],
});
