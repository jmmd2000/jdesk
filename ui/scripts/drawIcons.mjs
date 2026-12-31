// Draws the installed app's icons from static/icon.svg, and the numbers for the taskbar icon of the Windows window. Run it with `pnpm --filter jdesk-ui draw:icons`.
import { readFileSync } from "node:fs";
import path from "node:path";
import { chromium } from "@playwright/test";

const folder = path.join(import.meta.dirname, "../static");
const windowFolder = path.join(import.meta.dirname, "../../desktop/icons");
const picture = readFileSync(path.join(folder, "icon.svg"), "utf8");
/** The system cuts a maskable icon to its own shape, so it has square corners. */
const maskable = picture.replace(' rx="5"', "");

/** Windows shows it at 16 to 32 pixels, so the number fills it. */
function drawCount(text) {
  const size = text.length > 1 ? 11 : 13;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="8" fill="#3f5fe0" /><text x="8" y="8" dy="0.36em" text-anchor="middle" font-family="sans-serif" font-weight="700" font-size="${size}" fill="#fdfdfe">${text}</text></svg>`;
}

const counts = ["1", "2", "3", "4", "5", "6", "7", "8", "9"].map(text => ({ name: `count-${text}.png`, size: 32, svg: drawCount(text), folder: windowFolder }));

const icons = [
  { name: "icon-192.png", size: 192, svg: picture },
  { name: "icon-512.png", size: 512, svg: picture },
  { name: "icon-maskable-512.png", size: 512, svg: maskable },
].map(icon => ({ ...icon, folder }));
const more = { name: "count-more.png", size: 32, svg: drawCount("9+"), folder: windowFolder };

const browser = await chromium.launch();
for (const { name, size, svg, folder: target } of [...icons, ...counts, more]) {
  const page = await browser.newPage({ viewport: { width: size, height: size } });
  await page.setContent(`<style>body { margin: 0 } svg { display: block }</style>${svg}`);
  await page.screenshot({ path: path.join(target, name), omitBackground: true });
  await page.close();
}
await browser.close();
