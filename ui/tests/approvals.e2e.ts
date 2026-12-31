import { expect, type Locator, type Page } from "@playwright/test";
import { bellCommand, longCommand, trimCommand } from "./fakeHelper/approvalRequests";
import { chatIDs } from "./fakeHelper/chats";
import { askHelper, clickAnswer, clickAtOnce, startChat, watchProblems, test } from "./page";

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

/** Makes the thread longer, so the card moves up. */
async function moveCard(page: Page, card: Locator): Promise<void> {
  const before = await card.boundingBox();
  await page
    .locator(".column")
    .first()
    .evaluate(element => (element.style.paddingBottom = "40px"));
  await expect.poll(async () => (await card.boundingBox())?.y, { intervals: [20] }).not.toBe(before?.y);
}

/** Opens a new chat and leaves its message box once the approval is there. */
async function openChat(page: Page, text: string): Promise<void> {
  await page.goto(`/chat/${await startChat(page, text)}`);
  await expect(page.locator("main pre").first()).toBeVisible();
  await page.getByLabel("Message").blur();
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
  const place = await clickAtOnce(allowButton(first));
  const second = cardOf(page, bellCommand).first();
  await expect(second).toBeVisible();
  await page.mouse.click(place.x, place.y);
  await page.waitForTimeout(afterPause);
  await expect(second).toBeVisible();
  await clickAnswer(allowButton(second));
  await expect(second).toBeHidden();
});

test("a click just after the card moved doesn't answer it", async ({ page }) => {
  await openChat(page, "Run the command.");
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await moveCard(page, card);
  await clickAtOnce(allowButton(card));
  await page.waitForTimeout(afterPause);
  await expect(card).toBeVisible();
  await clickAnswer(allowButton(card));
  await expect(card).toBeHidden();
});

test("a press that starts in the pause doesn't answer when it ends after it", async ({ page }) => {
  await openChat(page, "Run the command.");
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await moveCard(page, card);
  const box = await allowButton(card).boundingBox();
  await page.mouse.move((box?.x ?? 0) + 10, (box?.y ?? 0) + 10);
  await page.mouse.down();
  await page.waitForTimeout(afterPause);
  await page.mouse.up();
  await page.waitForTimeout(200);
  await expect(card).toBeVisible();
  await clickAnswer(allowButton(card));
  await expect(card).toBeHidden();
});

test("a card that appears while the message box is empty leaves the keyboard to it", async ({ page }) => {
  const chatID = await startChat(page, "Trim the lamp.");
  await page.goto(`/chat/${chatID}`);
  const box = page.getByLabel("Message");
  await box.focus();
  await askHelper(page, "chat.prompt", { chat_id: chatID, text: "Run the command." });
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page.keyboard.type("yes");
  await expect(box).toHaveValue("yes");
  await page.waitForTimeout(200);
  await expect(card).toBeVisible();

  // Y answers once the box has been left for a moment.
  await box.fill("");
  await page.keyboard.press("Escape");
  await page.keyboard.press("y");
  await page.waitForTimeout(afterPause);
  await expect(card).toBeVisible();
  await page.keyboard.press("y");
  await expect(card).toBeHidden();
});

test("the keys answer nothing while the card is out of view or a button has the focus", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 720 });
  await askHelper(page, "chat.prompt", { chat_id: chatIDs.long, text: "Run the command." });
  await page.goto(`/chat/${chatIDs.long}`);
  const card = cardOf(page, trimCommand);
  await expect(card).toBeInViewport({ ratio: 0.99 });
  const thread = page.locator(".scroller");
  await thread.evaluate(element => (element.scrollTop -= element.clientHeight));
  await expect(card).not.toBeInViewport();
  await page.waitForTimeout(afterPause);
  await page.keyboard.press("y");
  await page.waitForTimeout(200);

  await thread.evaluate(element => (element.scrollTop = element.scrollHeight));
  await expect(card).toBeInViewport({ ratio: 0.99 });
  await page.getByRole("button", { name: "Attach" }).focus();
  await page.waitForTimeout(afterPause);
  await page.keyboard.press("y");
  await page.waitForTimeout(200);
  await expect(card).toBeVisible();
  await page.getByRole("button", { name: "Attach" }).blur();
  await page.waitForTimeout(afterPause);
  await page.keyboard.press("y");
  await expect(card).toBeHidden();
});

test("a word typed with nothing focused doesn't answer with the Y in it, and nor does a key held down", async ({ page }) => {
  await openChat(page, "Run the command.");
  const card = cardOf(page, trimCommand);
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page.keyboard.type("try", { delay: 80 });
  await page.waitForTimeout(200);
  await expect(card).toBeVisible();
  // The browser sees a second press with no release as a key that repeats.
  await page.keyboard.down("y");
  await page.waitForTimeout(afterPause);
  await page.keyboard.down("y");
  await page.waitForTimeout(200);
  await page.keyboard.up("y");
  await expect(card).toBeVisible();
  await page.waitForTimeout(afterPause);
  await page.keyboard.press("y");
  await expect(card).toBeHidden();
});

for (const place of ["chat", "Desk"]) {
  test(`in the ${place}, a long command can be denied at once and allowed only after its end was shown`, async ({ page }) => {
    const chatID = await startChat(page, "Run the long command.");
    if (place === "chat") await page.goto(`/chat/${chatID}`);
    const command = page.locator("pre", { hasText: "rm -rf" }).first();
    const card = page.locator("section").filter({ has: command }).first();
    await expect(command).toHaveText(longCommand);
    if (place === "chat") await page.getByLabel("Message").blur();
    await expect(card.getByRole("button", { name: /^Deny/ })).toHaveAttribute("aria-disabled", "false");
    await expect(card.getByText(/^\d+ more lines$/)).toBeVisible();
    await expect(allowButton(card)).toHaveAttribute("aria-disabled", "true");
    await clickAtOnce(allowButton(card));
    await page.keyboard.press("y");
    await page.waitForTimeout(200);
    await expect(card).toBeVisible();

    const more = card.getByRole("button", { name: /more line/ });
    await expect(async () => {
      await more.click({ timeout: 500 });
      await expect(more).toBeHidden({ timeout: 100 });
    }).toPass();
    await expect(command).toBeInViewport();
    await clickAnswer(allowButton(card));
    await expect(card).toBeHidden();
  });
}

test("a long list of what a folder runs can be refused at once and trusted only after its end was shown", async ({ page }) => {
  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/granary");
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill("Count the sacks.");
  await page.getByRole("button", { name: "Send" }).click();
  const question = page.getByRole("region", { name: "Trust ~/granary?" });
  const trust = question.getByRole("button", { name: "Trust" });
  await clickAtOnce(question.getByRole("button", { name: "Cancel" }));
  await expect(question.getByRole("button", { name: "Cancel" })).toHaveAttribute("aria-disabled", "false");
  await clickAtOnce(trust);
  await expect(question).toBeVisible();
  await expect(trust).toHaveAttribute("aria-disabled", "true");

  await question.getByText("--row 30", { exact: false }).scrollIntoViewIfNeeded();
  await clickAnswer(trust);
  await expect(page).toHaveURL(/\/chat\//);
});

const unshowable = "This request can't be shown";

for (const { text, refusal } of [
  { text: "Run the twin command.", refusal: "Stop" },
  { text: "Repeat the choice.", refusal: "Decline" },
]) {
  test(`a request with repeated options is refused in place of being shown: ${text}`, async ({ page }) => {
    const chatID = await startChat(page, text);
    const title = page.getByRole("region", { name: text });
    await expect(title.getByText(unshowable)).toBeVisible();
    await expect(page.getByRole("heading", { name: "Needs you" })).toBeVisible();

    await page.goto(`/chat/${chatID}`);
    const card = page.locator("section").filter({ hasText: unshowable });
    await expect(card).toBeVisible();
    await expect(card.getByRole("button")).toHaveText([refusal]);
    await clickAnswer(card.getByRole("button", { name: refusal }));
    await expect(card).toBeHidden();
  });
}

test("a card that can't be drawn leaves the Desk as it is, and its request can be denied", async ({ page }) => {
  await startChat(page, "Run the broken command.");
  const card = page.locator("section").filter({ hasText: unshowable }).first();
  await expect(card).toBeVisible();
  await expect(page.getByRole("link", { name: "Tide alerts" }).first()).toBeVisible();
  await clickAnswer(card.getByRole("button", { name: "Deny" }));
  await expect(card).toBeHidden();
  problems = problems.filter(problem => !problem.includes("A request could not be drawn"));
});
