import { expect, type Page } from "@playwright/test";
import { firstLayout, savedPart } from "../src/lib/shell/layout";
import { alertPath, reportPath } from "./fakeHelper/artefacts";
import { chatIDs, hostileDescription, hostileTitle } from "./fakeHelper/chats";
import { hostileLine } from "./fakeHelper/diffs";
import { hostileFile } from "./fakeHelper/files";
import { askHelper, clickAnswer, expectNoSidewaysScroll, watchProblems, test } from "./page";

/** What went wrong in the page. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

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
  await page.getByRole("link", { name: "Chats" }).click();
  await page.getByRole("link", { name: "Artefacts" }).click();
  await expect(page.getByRole("heading", { name: "lighthouse" })).toBeVisible();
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

/** A key does nothing just after the approval appears or the message box is left, so it is pressed until the approval has gone. */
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
  await page.keyboard.press("Escape");
  await pressUntilGone(page, "y", "Claude Code wants to run a command");
  await expect(page.getByText("That is done, and nothing else needed changing.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
  expect(problems).toEqual([]);
});

test("an approval in the messages that the helper left out arrives after the gap", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.getByLabel("Message").fill("Miss the command.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.locator(".prompt").last()).toHaveText("Miss the command.");
  await clickAnswer(page.getByRole("region", { name: "Claude Code wants to run a command" }).getByRole("button", { name: "Allow", exact: true }));
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
  expect(problems).toEqual([]);
});

test("a message whose answer was lost with the connection is sent again only once", async ({ page }) => {
  for (const address of [`/chat/${chatIDs.guide}`, "/new"]) {
    await page.goto(address);
    const box = page.getByLabel("Message");
    const text = `Drop the rope at ${address}.`;
    await box.fill(text);
    await page.getByRole("button", { name: "Send" }).click();
    await expect(page.getByRole("alert")).toHaveText("May not have been sent. Can't reach the helper.");
    await expect(box).toHaveValue(text);
    await expect(async () => {
      if ((await box.inputValue()) === text) await page.getByRole("button", { name: "Send" }).click();
      await expect(page).toHaveURL(/\/chat\//, { timeout: 500 });
      await expect(box).toHaveValue("", { timeout: 500 });
    }).toPass();
    await expect(page.locator(".prompt", { hasText: text })).toHaveCount(1);
    await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
    await expect(page.locator(".prompt", { hasText: text })).toHaveCount(1);
    await page.goto("/");
    if (address === "/new") await expect(page.getByRole("region", { name: "Chats" }).getByRole("link", { name: text })).toHaveCount(1);
  }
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
  await clickAnswer(page.getByRole("button", { name: "Answer" }));
  await expect(page.getByText("Needs an answer")).toBeVisible();
  await page.getByRole("radio", { name: "South wall" }).check();
  const other = page.getByLabel("Other");
  await other.fill("Only");
  await page.keyboard.down("Space");
  await page.keyboard.down("Space");
  await page.keyboard.up("Space");
  await expect(other).toHaveValue("Only  ");
  await other.fill("Only this year");
  await expectNoSidewaysScroll(page);
  await clickAnswer(page.getByRole("button", { name: "Answer" }));
  await expect(page.getByText("South wall, Only this year")).toBeVisible();
  await expect(page.getByText("Thanks. I'll go with that.")).toBeVisible();
  expect(problems).toEqual([]);
});

test("an approval that another window answered first says so", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.bait}`);
  await clickAnswer(page.getByRole("button", { name: "Deny" }));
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
  await clickAnswer(question.getByRole("button", { name: "Cancel" }));
  await expect(page).toHaveURL("/new");
  await expect(page.getByLabel("Message")).toHaveValue("Count the baskets.");

  await page.getByRole("button", { name: "Send" }).click();
  await clickAnswer(question.getByRole("button", { name: "Trust" }));
  await expect(page).toHaveURL(/\/chat\//);
  await expect(page.locator(".prompt")).toHaveText("Count the baskets.");
  expect(problems).toEqual([]);
});

test("the browser is told not to look up the hosts of links ahead of a click", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator('meta[http-equiv="x-dns-prefetch-control"]')).toHaveAttribute("content", "off");
});

test("a title with a script in it is shown as text and runs nothing", async ({ page }) => {
  for (const address of [`/chat/${chatIDs.hostile}`, "/desk", "/"]) {
    await page.goto(address);
    await expect(page.getByText(hostileTitle).locator("visible=true").first()).toBeVisible();
    await expect(page.locator("main img:not([src*='/_app/immutable/']), nav img:not([src*='/_app/immutable/']), main script, nav script")).toHaveCount(0);
    await expect(page).toHaveTitle(/ · jdesk$/);
  }
  expect(problems).toEqual([]);
});

/** The smallest PNG: one pixel. */
const pixel = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");

test("the clouds stand still when the PC asks for less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/new");
  const read = () => page.locator("canvas").evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
  await expect.poll(async () => (await read()).length).toBeGreaterThan(2000);
  const drawn = await read();
  await page.waitForTimeout(1000);
  expect(await read()).toBe(drawn);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect.poll(read).not.toBe(drawn);
});

test("a diagram and a document in a reply are drawn, and a diagram's own scripts and addresses do nothing", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.diagrams}`);
  const diagrams = page.getByRole("img", { name: "Diagram" });
  await expect(diagrams).toHaveCount(4);
  await expect(page.locator("figure").getByRole("heading", { name: "When an alert fails" })).toBeVisible();
  await expect(page.getByText(/^The diagram has a fault/)).toHaveCount(1);
  await expect(page.locator("figure a, figure img, figure image, figure foreignObject")).toHaveCount(0);
  expect(await diagrams.evaluateAll(drawn => drawn.some(diagram => /url\(|example\.com/.test(diagram.outerHTML)))).toBe(false);
  await expectNoSidewaysScroll(page);

  await page.getByRole("button", { name: "Source" }).last().click();
  await expect(page.getByText("# When an alert fails")).toBeVisible();
  expect(problems).toEqual([]);
});

test("a favourite model is at the top of the picker, also after a reload", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  const names = page.getByRole("menuitemradio");
  await page.getByRole("button", { name: /^Model:/ }).click();
  await expect(names.first()).not.toHaveText("GPT-5 Codex");
  await page.getByRole("menuitemradio", { name: "GPT-5 Codex" }).focus();
  await page.keyboard.press("f");
  await expect(names.first()).toContainText("GPT-5 Codex");
  await page.reload();
  await page.getByRole("button", { name: /^Model:/ }).click();
  await expect(names.first()).toContainText("GPT-5 Codex");
  await page.getByRole("menuitemcheckbox", { name: "Favourite GPT-5 Codex" }).click({ force: true });
  await expect(page.getByText("Favourites")).toBeHidden();
  expect(problems).toEqual([]);
});

test("a model of the chat's own agent and an effort are picked", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.guide}`);
  await page.getByRole("button", { name: "Model: Opus 5.6, Claude Code" }).click();
  await expectNoSidewaysScroll(page);
  await page.getByRole("menuitemradio", { name: "Haiku 5.5" }).click();
  await expect(page.getByRole("button", { name: "Model: Haiku 5.5, Claude Code" })).toBeVisible();

  await page.getByRole("button", { name: /^Effort/ }).click();
  await page.getByRole("menuitemradio", { name: "Low" }).click();
  await expect(page.getByRole("button", { name: "Effort: Low" })).toBeVisible();
  expect(problems).toEqual([]);
});

test("a chat gets a note, and is handed over once the text that goes out was shown", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.handedOver}`);
  await page.getByRole("button", { name: "Panels" }).click();
  const note = page.getByRole("region", { name: "Note" });
  await expect(note.getByText("No note yet")).toBeVisible();
  await note.getByRole("button", { name: "Write" }).click();
  await expect(note.getByText("Writing")).toBeVisible();
  await expect(note.getByRole("term")).toHaveText(["Done", "Decided", "Left"]);
  await expect(note.getByText("Writing")).toBeHidden();
  await page.getByRole("button", { name: "Close" }).click();
  await expect(page.locator(".prompt")).toHaveCount(2);

  const pick = async () => {
    await page.getByRole("button", { name: /^Model/ }).click();
    await page.getByRole("menuitemradio", { name: "Gemini 3 Pro" }).click();
  };
  const card = page.getByRole("region", { name: "Hand over to Antigravity" });
  await pick();
  await expect(card).toContainText("A page that shows the log.");
  await expect(card).toContainText("1 secret hidden");
  await expect(card).not.toContainText("sk-example");
  await expectNoSidewaysScroll(page);
  await card.getByRole("button", { name: "Cancel" }).click();
  await expect(card).toBeHidden();
  await expect(page.getByRole("button", { name: /^Model: .*, Claude Code$/ })).toBeVisible();

  // The text is out of date once another message is in, so the first yes shows the new one.
  await pick();
  await expect(card).toContainText("Write the log every hour.");
  await page.getByLabel("Message").fill("Trim the wick.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Done. The lamp is trimmed").last()).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
  await card.getByRole("button", { name: "Hand over" }).click();
  await expect(card).toContainText("Trim the wick.");
  await card.getByRole("button", { name: "Hand over" }).click();
  await expect(page.getByText("Continued in Antigravity")).toBeVisible();
  await expect(page.getByRole("button", { name: "Model: Gemini 3 Pro, Antigravity" })).toBeVisible();

  await page.getByLabel("Message").fill("Carry on.");
  await page.getByRole("button", { name: "Send" }).click();
  await page.getByRole("button", { name: "Handover" }).click();
  await expect(page.locator(".handover")).toContainText("Trim the wick.");
  expect(problems).toEqual([]);
});

test("a new chat sends the note it shows, and none once it was removed", async ({ page }) => {
  for (const isRemoved of [false, true]) {
    await page.goto("/new");
    await page.getByRole("button", { name: /^Folder/ }).click();
    await page.keyboard.type("~/paper-boats");
    await page.keyboard.press("Enter");
    const card = page.getByRole("region", { name: "Latest note in paper-boats" });
    await expect(card).toContainText("The names in both lists agree");
    await expectNoSidewaysScroll(page);
    if (isRemoved) await card.getByRole("button", { name: "Remove the note" }).click();
    await page.getByLabel("Message").fill("Fold a boat.");
    await page.getByRole("button", { name: "Send" }).click();
    await expect(page.locator(".prompt")).toHaveText("Fold a boat.");
    await expect(page.locator(".handover").getByRole("button", { name: "Note" })).toHaveCount(isRemoved ? 0 : 1);
  }
  expect(problems).toEqual([]);
});

test("a subagent's lane is opened from the panel, and a child's from the thread", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await page.getByRole("button", { name: "Panels" }).click();
  await page
    .getByRole("region", { name: "Subagents" })
    .getByRole("link", { name: /Find callers/ })
    .click();
  await expect(page.getByRole("button", { name: /Find callers/ })).toBeInViewport();
  await expect(page.getByText("Search sendAlert in src/")).toBeVisible();
  await expectNoSidewaysScroll(page);

  await page.goto(`/chat/${chatIDs.compared}`);
  await page.getByRole("button", { name: /worked out/ }).click();
  await expect(page.getByText("115 dB")).toBeVisible();
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Compare" }).click();
  await expect(page.getByRole("article", { name: "Gemini 3 Pro" })).toContainText("Two miles, in still air.");
  await expect(page.getByRole("article", { name: "GPT-5 Codex" })).toContainText("About 2.1 miles.");
  await expectNoSidewaysScroll(page);
  await page.getByRole("article", { name: "Gemini 3 Pro" }).getByRole("link", { name: "Open chat" }).click();
  await expect(page.getByRole("heading", { name: "Fog bell range, looked up" })).toBeVisible();
  await page.getByRole("link", { name: "Parent chat" }).click();
  await expect(page).toHaveURL(`/chat/${chatIDs.compared}`);
  expect(problems).toEqual([]);
});

test("a subagent's approval and a child's are answered in the parent", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.waitingSubagents}`);
  await expect(page.getByRole("region", { name: "Claude Code's subagent “Test the bell timer” wants to run a command" })).toBeVisible();
  const child = page.getByRole("region", { name: "“Check the rope” in Codex wants to run a command" });
  await expectNoSidewaysScroll(page);
  await clickAnswer(child.getByRole("button", { name: "Allow", exact: true }));
  await expect(child).toBeHidden();
  await expect(page.locator(".approval").getByText("Allowed")).toBeVisible();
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

/** Puts the panels where they are at the start. The fake helper keeps the layout from one test to the next. */
async function resetLayout(page: Page): Promise<void> {
  await page.goto("/desk");
  await askHelper(page, "layout.set", { layout: savedPart(firstLayout) });
}

/** The names of the panels in a dock, in order. */
function panelsIn(page: Page, dock: string) {
  return page.getByLabel(dock, { exact: true }).locator("[data-panel] h2");
}

test.describe("on a wide screen", () => {
  test.use({ viewport: { width: 1440, height: 900 } });
  test.beforeEach(({ page }) => resetLayout(page));

  test("a panel is moved with the keys, and is there in another window and after a reload", async ({ page, context }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    const other = await context.newPage();
    await other.goto("/desk");
    await expect(panelsIn(other, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Note"]);

    await page.getByRole("button", { name: "Move Usage" }).focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowDown");
    await expect(page.getByRole("menuitem", { name: "Move to bottom dock" })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("button", { name: "Move Usage" })).toBeFocused();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    await expect(panelsIn(other, "Bottom dock")).toHaveText(["Usage"]);

    await page.reload();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    await expect(panelsIn(page, "Right dock")).toHaveText(["Subagents", "Changes", "Artefacts", "Note"]);
    await expectNoSidewaysScroll(page);
    expect(problems).toEqual([]);
  });

  test("a panel is dragged by its handle, and a dock with no panels closes", async ({ page }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    await page.getByRole("button", { name: "Move Usage" }).click();
    await page.getByRole("menuitem", { name: "Move to bottom dock" }).click();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    const subagents = await page.locator("[data-panel=subagents] h2").boundingBox();
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.down();
    await page.mouse.move(1200, 200, { steps: 3 });
    await page.mouse.move(1200, subagents?.y ?? 0, { steps: 3 });
    await page.mouse.up();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Note"]);

    // A drag that ends on the handle it started on is not a click on it.
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.down();
    await page.mouse.move(1200, 200);
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.up();
    await expect(page.locator("[data-dock=bottom]")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Bottom dock" })).toBeDisabled();
    await expect(page.getByRole("menu")).toHaveCount(0);
    expect(problems).toEqual([]);
  });

  test("a hidden panel comes back from the list of panels", async ({ page }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    await page.getByRole("button", { name: "Move Usage" }).click();
    await page.getByRole("menuitem", { name: "Hide" }).click();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Subagents", "Changes", "Artefacts", "Note"]);
    await page.getByRole("button", { name: "Panels" }).click();
    await page.getByRole("menuitemcheckbox", { name: "Usage" }).click();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Note"]);
  });
});

test("a panel is moved on a phone, and is there after a reload", async ({ page }) => {
  await resetLayout(page);
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await page.getByRole("button", { name: "Panels" }).click();
  const titles = page.getByRole("dialog").locator("[data-panel] h2");
  await expect(titles).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Note"]);
  await expect(page.getByRole("region", { name: "Codex" }).getByText("Used up")).toBeVisible();
  expect(await page.getByRole("dialog").evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
  // A scroll closes the menu, so the panel is brought into view first.
  await page.getByRole("region", { name: "Changes" }).getByRole("link").last().scrollIntoViewIfNeeded();
  await page.getByRole("button", { name: "Move Changes" }).scrollIntoViewIfNeeded();
  await page.waitForTimeout(100);
  await page.getByRole("button", { name: "Move Changes" }).click();
  await page.getByRole("menuitem", { name: "Move up" }).click();
  await expect(titles).toHaveText(["Usage", "Changes", "Subagents", "Artefacts", "Note"]);
  await page.reload();
  await page.getByRole("button", { name: "Panels" }).click();
  await expect(titles).toHaveText(["Usage", "Changes", "Subagents", "Artefacts", "Note"]);
  expect(problems).toEqual([]);
});

test("a change is read and leads back to its call, which is far above the loaded page", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.long}`);
  await page.getByRole("button", { name: "Panels" }).click();
  await page.getByRole("link", { name: /stations\.json/ }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.locator("tr.added")).toHaveCount(500);
  await page.getByRole("button", { name: "Show 500 more lines" }).click();
  await expect(page.locator("tr.added")).toHaveCount(1_000);
  await expectNoSidewaysScroll(page);
  await page.getByRole("link", { name: "Show in chat" }).click();
  await expect(page.locator(".scroller").getByText("Write stations.json")).toBeInViewport();
  expect(problems).toEqual([]);
});

test("a changed file with a script in its name and its text is shown as text and runs nothing", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.hostile}/changes`);
  await page.getByRole("link", { name: hostileFile }).click();
  await expect(page.getByText(hostileLine, { exact: true })).toBeVisible();
  await expect(page.getByText("\\u202e")).toBeVisible();
  await expect(page.locator("main img, main script")).toHaveCount(0);
  await expect(page).toHaveTitle(/ · jdesk$/);
  expect(problems).toEqual([]);
});

test("an artefact opens from the thread on a phone and its version is changed", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await page.getByRole("link", { name: reportPath }).last().click();
  const artefact = page.getByRole("article", { name: reportPath });
  await expect(artefact.getByRole("heading", { name: "Results" })).toBeVisible();
  await expect(artefact.getByText("Older version")).toBeHidden();
  await expectNoSidewaysScroll(page);

  await artefact.getByRole("list", { name: "Versions" }).getByRole("link", { name: /^1 · / }).click();
  await expect(artefact.getByText("Older version: 1 of 2")).toBeVisible();
  await expect(artefact.getByText("This is a first draft.")).toBeVisible();
  await expectNoSidewaysScroll(page);
  await artefact.getByRole("link", { name: "Show newest" }).click();
  await expect(artefact.getByRole("heading", { name: "Results" })).toBeVisible();
  await page.getByRole("link", { name: "Chat", exact: true }).click();
  await expect(page.locator(".prompt").last()).toBeVisible();
  expect(problems).toEqual([]);
});

test("scripts in a page are off until they are allowed, and the choice is kept", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await page.getByRole("link", { name: alertPath }).click();
  const frame = page.frameLocator("iframe");
  await expect(frame.getByRole("heading", { name: "Alert flow" })).toBeVisible();
  await frame.getByRole("button", { name: "Add an alert" }).click();
  await expect(frame.locator("#queued")).toHaveText("3");

  await page.getByRole("button", { name: "Allow scripts" }).click();
  await expect(page.getByText("Scripts on")).toBeVisible();
  await expect(async () => {
    await frame.getByRole("button", { name: "Add an alert" }).click({ timeout: 1_000 });
    await expect(frame.locator("#queued")).not.toHaveText("3", { timeout: 200 });
  }).toPass();
  await expectNoSidewaysScroll(page);
  await page.reload();
  await expect(page.getByText("Scripts on")).toBeVisible();
  await page.getByRole("button", { name: "Turn off" }).click();
  await expect(page.getByText("Scripts off")).toBeVisible();
});
