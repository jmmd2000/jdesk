import { expect, type Page } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { clickAtOnce, test } from "./page";

/** Longer than the time in which a button that changed takes no press. */
const pause = 700;

async function startTurn(page: Page): Promise<void> {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.getByLabel("Message", { exact: true }).fill("Wait for the tide.");
  await page.keyboard.press("Enter");
  await expect(page.locator("main").getByText("watch-tide --station 4").last()).toBeVisible();
  await page.waitForTimeout(pause);
}

test("a second click on Send doesn't stop the turn, and Stop still does", async ({ page }) => {
  await startTurn(page);
  await page.getByLabel("Message", { exact: true }).fill("Then ring the bell.");
  await page.waitForTimeout(pause);
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  const place = await clickAtOnce(page.getByRole("button", { name: "Send", exact: true }));
  await expect(page.getByRole("button", { name: "Send", exact: true })).toHaveCount(0);
  await page.mouse.click(place.x, place.y);
  await expect(page.getByRole("region", { name: "Waiting to send" })).toContainText("Then ring the bell.");
  await page.waitForTimeout(pause);
  await expect(page.getByRole("button", { name: "Stopping" })).toHaveCount(0);

  await page.mouse.click(place.x, place.y);
  await expect(page.getByRole("button", { name: "Stopping" })).toBeVisible();
  await page.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByRole("button", { name: "Stopping" })).toHaveCount(0);
});

test("a press that starts on Stop doesn't send when it ends on Send", async ({ page }) => {
  await startTurn(page);
  const box = await page.getByRole("button", { name: "Stop", exact: true }).boundingBox();
  if (!box) throw new Error("The button isn't drawn");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.getByLabel("Message", { exact: true }).fill("Then ring the bell.");
  await page.waitForTimeout(pause);
  await page.mouse.up();
  await page.waitForTimeout(pause);
  await expect(page.getByLabel("Message", { exact: true })).toHaveValue("Then ring the bell.");
  await expect(page.getByRole("button", { name: "Stopping" })).toHaveCount(0);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByRole("button", { name: "Stopping" })).toBeVisible();
  // The next test finds the chat with nothing running.
  await expect(page.getByRole("button", { name: "Stopping" })).toHaveCount(0);
});
