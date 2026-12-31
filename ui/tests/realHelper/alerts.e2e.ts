import { expect } from "@playwright/test";
import { startChat, send, expectIdle, test } from "./page";
import { ends, says } from "./script";

const script = { prompts: { Hello: [says("Hello."), ends()] } };

test("an alert comes for a chat once the user no longer looks at it", async ({ page, helper }) => {
  await page.goto("/settings");
  await page.getByRole("switch", { name: "Finished" }).click();
  await startChat(page, helper.makeFolder("notes", script), "Hello");
  await expectIdle(page);
  // Longer than the helper waits before it shows an alert.
  await page.waitForTimeout(4_500);
  expect(helper.readAlerts()).toEqual([]);

  await page.evaluate(() => {
    document.hasFocus = () => false;
    window.dispatchEvent(new Event("blur"));
  });
  await send(page, "Hello");
  await expect.poll(() => helper.readAlerts(), { timeout: 10_000 }).toHaveLength(1);
  expect(helper.readAlerts()[0]).toMatchObject({ line: "Finished", browser_link: page.url() });
});

test("the window's way to open a chat keeps what is typed", async ({ page, helper }) => {
  await startChat(page, helper.makeFolder("notes", script), "Hello");
  await expectIdle(page);
  const address = page.url();
  await page.getByRole("link", { name: "Settings" }).click();
  await expect(page).toHaveURL(/\/settings$/);
  await page.evaluate(() => Object.assign(window, { isSamePage: true }));
  await page.goto(`${page.url()}#open=${new URL(address).pathname}`);
  await expect(page).toHaveURL(address);
  expect(await page.evaluate(() => "isSamePage" in window)).toBe(true);
});
