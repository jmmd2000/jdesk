import { expect } from "@playwright/test";
import { startChat, test } from "./page";
import { ends, says } from "./script";

// What an open page does when its files are gone, or don't arrive.

/** The browser itself reports each connection that failed. */
function dropLostConnections(problems: string[]): void {
  const others = problems.filter(problem => !problem.includes("ERR_CONNECTION_"));
  problems.length = 0;
  problems.push(...others);
}

test("a page of an older build loads the new one with the next link, and keeps what was typed", async ({ page, helper, problems }) => {
  await startChat(page, helper.makeFolder("mill", { prompts: { "Grind the oats.": [says("They are ground."), ends()] } }), "Grind the oats.");
  await expect(page.getByText("They are ground.")).toBeVisible();
  const chatAddress = page.url();
  await page.getByLabel("Message").fill("Now the barley");

  helper.replaceInterface();
  const look = page.waitForResponse("**/_app/version.json", { timeout: 30_000 });
  await helper.crashAndStart();
  await look;
  const isLoaded = page.waitForEvent("load");
  await page.getByRole("link", { name: "Settings" }).first().click();
  await isLoaded;
  await expect(
    page
      .getByRole("region", { name: "Appearance" })
      .or(page.getByRole("heading", { name: "Appearance" }))
      .first()
  ).toBeVisible();
  await expect(page.locator('link[href*="bundle.other.js"]')).toHaveCount(1);

  await page.goto(chatAddress);
  await expect(page.getByLabel("Message")).toHaveValue("Now the barley");
  dropLostConnections(problems);
});

test("a page without its stylesheet loads again, once", async ({ page, problems }) => {
  let requests = 0;
  await page.route("**/*.css", async route => {
    requests += 1;
    await route.abort("connectionreset");
  });
  await page.reload();
  await expect.poll(() => requests).toBe(2);
  await page.waitForTimeout(500);
  expect(requests).toBe(2);

  await page.unroute("**/*.css");
  await page.reload();
  await page.route("**/*.css", async route => {
    requests += 1;
    await (requests === 3 ? route.abort("connectionreset") : route.continue());
  });
  await page.reload();
  await expect(page.locator(".shell")).toHaveCSS("display", "grid");
  expect(requests).toBe(4);
  dropLostConnections(problems);
});
