// Draws the installed app's icons from static/icon.svg. Run it with `pnpm --filter jdesk-ui draw:icons`.
import { readFileSync } from "node:fs";
import path from "node:path";
import { chromium } from "@playwright/test";

const folder = path.join(import.meta.dirname, "../static");
const picture = readFileSync(path.join(folder, "icon.svg"), "utf8");
/** The system cuts a maskable icon to its own shape, so it has square corners. */
const maskable = picture.replace(' rx="5"', "");

const icons = [
  { name: "icon-192.png", size: 192, svg: picture },
  { name: "icon-512.png", size: 512, svg: picture },
  { name: "icon-maskable-512.png", size: 512, svg: maskable },
];

const browser = await chromium.launch();
for (const { name, size, svg } of icons) {
  const page = await browser.newPage({ viewport: { width: size, height: size } });
  await page.setContent(`<style>body { margin: 0 } svg { display: block }</style>${svg}`);
  await page.screenshot({ path: path.join(folder, name), omitBackground: true });
  await page.close();
}
await browser.close();
