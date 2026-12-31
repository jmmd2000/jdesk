import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vitest/config";
import { fakeHelperPort } from "./tests/fakeHelper/port.ts";

export default defineConfig({
  plugins: [
    sveltekit({
      compilerOptions: {
        runes: ({ filename }) => (filename.split(/[/\\]/).includes("node_modules") ? undefined : true),
      },
      // The helper serves these files and answers every unknown path with the fallback page.
      adapter: adapter({ fallback: "index.html" }),
      typescript: {
        config: tsconfig => {
          tsconfig.include.push("../playwright.config.ts");
        },
      },
    }),
  ],
  server: {
    port: 48601,
    strictPort: true,
    proxy: {
      "/api": { target: `http://127.0.0.1:${fakeHelperPort}`, ws: true },
      "/start": { target: `http://127.0.0.1:${fakeHelperPort}` },
      "/content": { target: `http://127.0.0.1:${fakeHelperPort}` },
    },
  },
  build: {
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
