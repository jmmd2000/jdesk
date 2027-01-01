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
  await page.addInitScript(() => localStorage.setItem("whileWorking", "wait"));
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

test("a message goes into the turn that runs, and Alt Enter lets it wait", async ({ page }) => {
  await startTurn(page);
  const box = page.getByLabel("Message", { exact: true });
  const waiting = page.getByRole("region", { name: "Waiting to send" });
  await box.fill("Ring the bell too.");
  await page.keyboard.press("Enter");
  const sentLabel = "Sent. Claude reads these after this step.";
  const sent = page.getByRole("region", { name: sentLabel });
  await expect(sent.getByRole("heading", { name: sentLabel })).toHaveCount(1);
  await expect(sent.getByRole("listitem")).toHaveText("Ring the bell too.");
  await expect(sent.getByRole("button", { name: "Remove" })).toHaveCount(0);
  await expect(page.locator("main .prompt").last()).toContainText("Ring the bell too.");

  await box.fill("Then sweep the stairs.");
  await page.keyboard.press("Alt+Enter");
  await expect(waiting).toContainText(/Waiting to send:\s*Then sweep the stairs\./);
  await waiting.getByRole("button", { name: "Remove" }).click();
  await page.waitForTimeout(pause);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByRole("button", { name: "Stopping" })).toBeVisible();
  // The next test finds the chat with nothing running.
  await expect(page.getByRole("button", { name: "Stopping" })).toHaveCount(0);
});

test("with Ctrl Enter to send, Enter starts a new line", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("sendKey", "controlEnter"));
  await page.goto(`/chat/${chatIDs.guide}`);
  const box = page.getByLabel("Message", { exact: true });
  await box.fill("Trim the lamp.");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Then sleep.");
  await expect(box).toHaveValue("Trim the lamp.\nThen sleep.");
  await page.keyboard.press("Control+Enter");
  await expect(page.locator("main .prompt").last()).toContainText("Then sleep.");
  await expect(box).toHaveValue("");
  await expect(page.getByText("Done. The lamp is trimmed").last()).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toHaveCount(0);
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
