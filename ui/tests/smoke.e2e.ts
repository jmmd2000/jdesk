import { expect, test, type Page } from "@playwright/test";
import { chatIDs, hostileDescription, hostileTitle } from "./fakeHelper/chats";
import { hostileFile } from "./fakeHelper/files";

/** Page errors and console errors. The browser reports a break of the content policy as a console error. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = [];
  page.on("pageerror", error => problems.push(`crash: ${error.message}`));
  page.on("console", message => {
    if (message.type() === "error") problems.push(`console: ${message.text()}`);
  });
});

/** The page itself never scrolls, so each part that scrolls down is checked for sideways scroll too. */
async function expectNoSidewaysScroll(page: Page): Promise<void> {
  const tooWide = await page.evaluate(() =>
    [document.documentElement, ...document.querySelectorAll("nav, main, main > *")].filter(element => element.scrollWidth > element.clientWidth).map(element => element.outerHTML.slice(0, 80))
  );
  expect(tooWide).toEqual([]);
}

test("the chat list and every kind of chat open on a phone", async ({ page }) => {
  await page.goto("/");
  const links = page.getByRole("region", { name: "Chats" }).getByRole("link");
  await expect(links.first()).toBeVisible();
  await expectNoSidewaysScroll(page);

  for (let index = 0; index < (await links.count()); index++) {
    await links.nth(index).click();
    await expect(page.locator(".prompt").last()).toBeVisible();
    await expectNoSidewaysScroll(page);
    await page.getByRole("link", { name: "Chats" }).click();
  }
  await page.getByRole("link", { name: "Desk" }).click();
  await expect(page.getByRole("heading", { name: "Needs you" })).toBeVisible();
  await expectNoSidewaysScroll(page);
  expect(problems).toEqual([]);
});

test("a chat opens at its end and loads older pages without moving what is being read", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.long}`);
  const newest = page.getByText("Check the name of station 60.");
  await expect(newest).toBeInViewport();
  await expect(page.getByText("Check the name of station 1.", { exact: true })).toHaveCount(0);

  // A font that arrives late changes the height of the text.
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  const read = page.getByText("Check the name of station 45.");
  await read.scrollIntoViewIfNeeded();
  const placeBefore = await read.boundingBox();
  await expect(page.getByText("Check the name of station 40.")).toBeAttached();
  expect(await read.boundingBox()).toEqual(placeBefore);

  const thread = page.locator(".scroller");
  await expect(async () => {
    await thread.evaluate(element => (element.scrollTop = 0));
    await expect(page.getByText("Check the name of station 1.", { exact: true })).toBeInViewport({ timeout: 100 });
  }).toPass();
  expect(problems).toEqual([]);
});

test("a reply grows while its turn runs", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.liveTurn}`);
  await expect(page.getByText("The third needs a station that has never reported")).toBeInViewport({ timeout: 20_000 });
  expect(problems).toEqual([]);
});

/** A key does nothing just after the approval appears, so it is pressed until the approval has gone. */
async function pressUntilGone(page: Page, key: string, name: string): Promise<void> {
  await expect(async () => {
    await page.keyboard.press(key);
    await expect(page.getByRole("region", { name })).toBeHidden({ timeout: 200 });
  }).toPass();
}

test("a message is sent, its approval is answered with a key and the turn ends", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.getByLabel("Message").fill("Run the command for the lamp.");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Message")).toHaveValue("");
  await expect(page.getByRole("region", { name: "Claude Code wants to run a command" })).toBeVisible();
  await pressUntilGone(page, "y", "Claude Code wants to run a command");
  await expect(page.getByText("That is done, and nothing else needed changing.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
  expect(problems).toEqual([]);
});

test("the keys of an approval are letters while a message is being written", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  const approval = page.getByRole("region", { name: "Codex wants to run a command" });
  await expect(approval).toBeVisible();
  // Longer than the time in which a key does nothing anywhere.
  await page.waitForTimeout(700);
  await page.getByLabel("Message").pressSequentially("yn");
  await expect(page.getByLabel("Message")).toHaveValue("yn");
  await expect(approval).toBeVisible();
});

test("a question is answered with a choice and a note", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.pruning}`);
  await page.getByRole("button", { name: "Answer" }).click();
  await expect(page.getByText("Needs an answer")).toBeVisible();
  await page.getByRole("radio", { name: "South wall" }).check();
  await page.getByLabel("Other").fill("Only this year");
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Answer" }).click();
  await expect(page.getByText("South wall, Only this year")).toBeVisible();
  await expect(page.getByText("Thanks. I'll go with that.")).toBeVisible();
  expect(problems).toEqual([]);
});

test("an approval that another window answered first says so", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.bait}`);
  await page.getByRole("button", { name: "Deny" }).click();
  await expect(page.getByText("Allowed in another window")).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
  await expect(page.getByText("Allowed in another window")).toBeVisible();
  expect(problems).toEqual([]);
});

test("messages held after a failed turn are removed or sent, and a turn is stopped", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.planLimit}`);
  const held = page.getByRole("region", { name: "Held because the turn failed" });
  await held.getByRole("button", { name: "Remove" }).first().click();
  await expect(held.getByRole("listitem")).toHaveText([/Then write the totals/]);
  await held.getByRole("button", { name: "Send" }).click();
  await expect(held).toBeHidden();
  await expect(page.getByText("Done. The lamp is trimmed")).toBeVisible();

  await page.getByLabel("Message").fill("Wait for the tide.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("watch-tide --station 4")).toBeVisible();
  await page.getByLabel("Message").fill("Then ring the bell.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("region", { name: "Waiting to send" })).toBeVisible();
  await page.getByRole("button", { name: "Stop" }).click();
  await expect(page.locator("main").getByText("Stopping")).toBeVisible();
  await expect(page.getByRole("region", { name: "Held because the turn was cancelled" })).toContainText("Then ring the bell.");
  expect(problems).toEqual([]);
});

test("a new chat asks before it starts in a folder that would run something", async ({ page }) => {
  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/orchard");
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill("Count the baskets.");
  await page.getByRole("button", { name: "Send" }).click();
  const question = page.getByRole("region", { name: "Trust ~/orchard?" });
  await expect(question).toContainText("node scripts/count-baskets.js");
  await expectNoSidewaysScroll(page);
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(page).toHaveURL("/new");
  await expect(page.getByLabel("Message")).toHaveValue("Count the baskets.");

  await page.getByRole("button", { name: "Send" }).click();
  await question.getByRole("button", { name: "Trust" }).click();
  await expect(page).toHaveURL(/\/chat\//);
  await expect(page.locator(".prompt")).toHaveText("Count the baskets.");
  expect(problems).toEqual([]);
});

test("a title with a script in it is shown as text and runs nothing", async ({ page }) => {
  for (const address of [`/chat/${chatIDs.hostile}`, "/desk", "/"]) {
    await page.goto(address);
    await expect(page.getByText(hostileTitle).locator("visible=true").first()).toBeVisible();
    await expect(page.locator("main img, nav img, main script, nav script")).toHaveCount(0);
    await expect(page).toHaveTitle(/ · jdesk$/);
  }
  expect(problems).toEqual([]);
});

/** The smallest PNG: one pixel. */
const pixel = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");

test("a model is picked, and one that another agent runs leaves the chat where it is", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.getByRole("button", { name: "Model: Opus 5.6, Claude Code" }).click();
  await expectNoSidewaysScroll(page);
  await page.getByRole("menuitemradio", { name: "Haiku 5.5" }).click();
  await page.getByRole("button", { name: "Model: Haiku 5.5, Claude Code" }).click();
  await page.getByRole("menuitemradio", { name: "Gemini 3 Pro" }).click();
  await expect(page.getByRole("region", { name: "Handover to Antigravity" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Model: Haiku 5.5, Claude Code" })).toBeVisible();

  await page.getByRole("button", { name: /^Effort/ }).click();
  await page.getByRole("menuitemradio", { name: "Low" }).click();
  await expect(page.getByRole("button", { name: "Effort: Low" })).toBeVisible();
  expect(problems).toEqual([]);
});

test("a new chat starts with the agent that runs the picked model", async ({ page }) => {
  await page.goto("/new");
  await page.getByRole("button", { name: /^Model/ }).click();
  await page.getByRole("menuitemradio", { name: "Sonnet 5.6" }).last().click();
  await page.getByLabel("Message").fill("Trim the lamp.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page).toHaveURL(/\/chat\//);
  await expect(page.getByRole("button", { name: "Model: Sonnet 5.6, Antigravity" })).toBeVisible();
  expect(problems).toEqual([]);
});

test("a slash command and a file name are picked with the keys", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  const box = page.getByLabel("Message");
  await box.pressSequentially("/re");
  await expect(page.getByRole("option")).toHaveText([/^\/review/, /^\/code-review/]);
  await expectNoSidewaysScroll(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(box).toHaveValue("/code-review ");
  await box.pressSequentially("@night");
  await expect(page.getByRole("option")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(box).toHaveValue('/code-review @"docs/night log.md" ');
  await page.keyboard.press("Enter");
  await expect(page.locator(".prompt").last()).toHaveText('/code-review @"docs/night log.md"');
  await expect(page.locator(".reply").last()).toHaveText("The command /code-review is done.");
  expect(problems).toEqual([]);
});

test("files are attached, refused, removed and sent", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.locator("input[type=file]").setInputFiles([
    { name: "lamp.png", mimeType: "image/png", buffer: pixel },
    { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("The wick is short.") },
    { name: "extra.txt", mimeType: "text/plain", buffer: Buffer.from("Not this one.") },
    { name: "lamp.zip", mimeType: "application/zip", buffer: Buffer.from("PK\u0003\u0004\u0000") },
  ]);
  await expect(page.getByRole("alert")).toHaveText(/^lamp\.zip /);
  await page.getByRole("button", { name: "Remove extra.txt" }).click();
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Send" }).click();
  const sent = page.locator(".prompt").last();
  await expect(sent.getByRole("listitem")).toHaveCount(2);
  await expect(sent.getByText("notes.txt")).toBeVisible();
  await expect.poll(() => sent.getByRole("img", { name: "lamp.png" }).evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1);
  await expect(page.getByRole("button", { name: /^Remove/ })).toHaveCount(0);
  await expect(page.getByText("I have read lamp.png and notes.txt.")).toBeVisible();
  expect(problems).toEqual([]);
});

test("a file name and a command description with a script in them are shown as text and run nothing", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.hostile}`);
  const box = page.getByLabel("Message");
  await box.fill("/fold");
  await expect(page.getByRole("option")).toContainText(hostileDescription);
  await box.fill("@");
  await expect(page.getByRole("option").first()).toHaveText(hostileFile);
  await box.fill("");
  await page.locator("input[type=file]").setInputFiles({ name: hostileFile, mimeType: "text/plain", buffer: Buffer.from("A boat.") });
  await expect(page.getByText(hostileFile)).toBeVisible();
  await expect(page.locator("main img, main script")).toHaveCount(0);
  await expect(page).toHaveTitle(/ · jdesk$/);
  expect(problems).toEqual([]);
});
