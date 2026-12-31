import { defineConfig } from "@playwright/test";

const port = 48620;

export default defineConfig({
  testDir: "tests",
  testMatch: "**/*.e2e.ts",
  workers: 1,
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    viewport: { width: 390, height: 844 },
    contextOptions: { reducedMotion: "reduce" },
  },
  webServer: { command: `pnpm build && pnpm fake-helper ${port}`, port },
});
