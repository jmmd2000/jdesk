import { expect, test, type Locator, type Page } from "@playwright/test";
import { bellCommand, trimCommand } from "./fakeHelper/approvalRequests";
import { startChat, watchProblems } from "./page";

// An approval lets an agent run a command, so a press that was meant for something else never answers one.

/** Longer than the pause in which a card takes no answer. */
const afterPause = 800;

/** What went wrong in the page. */
let problems: string[];

test.use({ viewport: { width: 1440, height: 900 } });

test.beforeEach(async ({ page }) => {
  problems = watchProblems(page);
  await page.goto("/desk");
});

test.afterEach(() => expect(problems).toEqual([]));

/** The open card that asks for a command. */
function cardOf(page: Page, command: string): Locator {
  return page.locator("section").filter({ has: page.locator("pre", { hasText: command }) });
}

function allowButton(card: Locator): Locator {
  return card.getByRole("button", { name: /^Allow/ });
}

/** Clicks a button where it is now, and doesn't wait until it can be clicked. */
async function clickAtOnce(page: Page, button: Locator): Promise<{ x: number; y: number }> {
  const box = await button.boundingBox();
  if (!box) throw new Error("The button isn't drawn");
  const place = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.click(place.x, place.y);
  return place;
}

async function openChat(page: Page, text: string): Promise<void> {
  await page.goto(`/chat/${await startChat(page, text)}`);
}

test("a second Y pressed at once doesn't answer the next approval", async ({ page }) => {
  await openChat(page, "Run two commands.");
  await expect(cardOf(page, bellCommand)).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page.keyboard.press("y");
  await expect(cardOf(page, trimCommand)).toBeHidden();
  await page.keyboard.press("y");
  await page.waitForTimeout(afterPause);
  await expect(cardOf(page, bellCommand)).toBeVisible();
  await page.keyboard.press("y");
  await expect(cardOf(page, bellCommand)).toBeHidden();
});

test("a double-click on the Desk doesn't answer the approval that takes the place of the first", async ({ page }) => {
  await startChat(page, "Run two commands.");
  const first = cardOf(page, trimCommand).first();
  await expect(first).toBeVisible();
  await page.waitForTimeout(afterPause);
  const place = await clickAtOnce(page, allowButton(first));
  const second = cardOf(page, bellCommand).first();
  await expect(second).toBeVisible();
  await page.mouse.click(place.x, place.y);
  await page.waitForTimeout(afterPause);
  await expect(second).toBeVisible();
  await allowButton(second).click();
  await expect(second).toBeHidden();
});

test("a click just after the card moved doesn't answer it", async ({ page }) => {
  await openChat(page, "Run the command.");
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page
    .locator(".column")
    .first()
    .evaluate(element => (element.style.paddingBottom = "40px"));
  await clickAtOnce(page, allowButton(card));
  await page.waitForTimeout(afterPause);
  await expect(card).toBeVisible();
  await allowButton(card).click();
  await expect(card).toBeHidden();
});

test("a press that starts in the pause doesn't answer when it ends after it", async ({ page }) => {
  await openChat(page, "Run the command.");
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page
    .locator(".column")
    .first()
    .evaluate(element => (element.style.paddingBottom = "40px"));
  const box = await allowButton(card).boundingBox();
  await page.mouse.move((box?.x ?? 0) + 10, (box?.y ?? 0) + 10);
  await page.mouse.down();
  await page.waitForTimeout(afterPause);
  await page.mouse.up();
  await page.waitForTimeout(200);
  await expect(card).toBeVisible();
  await allowButton(card).click();
  await expect(card).toBeHidden();
});
