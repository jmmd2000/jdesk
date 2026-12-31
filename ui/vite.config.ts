import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vitest/config";
import { helperProxy, readHelperOrigin } from "./helperProxy.ts";
import { fakeHelperPort } from "./tests/fakeHelper/port.ts";

const developmentPort = 48601;
const helperOrigin = readHelperOrigin(process.env.JDESK_HELPER || `http://127.0.0.1:${fakeHelperPort}`);

export default defineConfig({
  plugins: [
    sveltekit({
      compilerOptions: {
        runes: ({ filename }) => (filename.split(/[/\\]/).includes("node_modules") ? undefined : true),
      },
      // The helper serves these files and answers every unknown path with the fallback page.
      adapter: adapter({ fallback: "index.html" }),
      // With a stylesheet for each page, a page can show before its own has arrived, and stays without it when that request fails.
      output: { bundleStrategy: "single" },
      typescript: {
        config: tsconfig => {
          tsconfig.include.push("../playwright.config.ts", "../helperProxy.ts");
        },
      },
    }),
  ],
  server: {
    port: developmentPort,
    strictPort: true,
    proxy: helperProxy(helperOrigin, developmentPort),
  },
  build: {
    // `scripts/writeNotices.mjs` reads it. It is not among the files that are served.
    license: { fileName: ".vite/licenses.json" },
    // The content policy allows files from the app's own address only, so a small picture or font can't be put inside the stylesheet.
    assetsInlineLimit: 0,
    // The first versions with light-dark(). For older ones the build works the colours out once for the whole page.
    cssTarget: ["chrome123", "firefox120", "safari17.5"],
  },
  test: {
    expect: { requireAssertions: true },
    include: ["src/**/*.test.ts"],
  },
});
