import { expect } from "@playwright/test";
import { alertPath } from "./fakeHelper/artefacts";
import { chatIDs } from "./fakeHelper/chats";
import { hostileSessionTitle } from "./fakeHelper/outsideChats";
import { expectNoSidewaysScroll, watchProblems, test } from "./page";

// Chats from outside jdesk, search, the archive and the set-up check.

/** What went wrong in the page. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

test("a chat from outside is opened and sent a message, and its menu continues it in a copy", async ({ page }) => {
  await page.goto("/");
  // The tests before this one can have opened it.
  await page
    .getByRole("region", { name: "Chats" })
    .getByRole("link", { name: /Net repairs/ })
    .click();
  await expect(page).toHaveURL(`/chat/${chatIDs.netRepairs}`);
  await expect(page.getByText("tie new mesh from the top left knot")).toBeVisible();
  await expectNoSidewaysScroll(page);
  await page.getByLabel("Message").fill("Trim the loose ends.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.locator(".prompt").last()).toHaveText("Trim the loose ends.");
  await expect(page.locator(".segment")).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden({ timeout: 20_000 });

  await page.getByRole("button", { name: "Chat menu" }).click();
  await page.getByRole("menuitem", { name: "Continue in a copy" }).click();
  await expect(page.locator(".segment").last()).toContainText("Continued in a copy");
  await page.getByRole("button", { name: "Chat menu" }).click();
  await expect(page.getByRole("menuitem", { name: "Rename" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Continue in a copy" })).toHaveCount(0);
  expect(problems).toEqual([]);
});

test("a message stays in the box while another program has the chat open", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.mooringRope}`);
  await page.getByLabel("Message").fill("And in the rain?");
  await page.getByRole("button", { name: "Send" }).click();
  const notice = page.getByRole("region", { name: "Open in another program" });
  await expect(notice).toBeVisible();
  await expect(page.getByLabel("Message")).toHaveValue("And in the rain?");
  await expectNoSidewaysScroll(page);
  await notice.getByRole("button", { name: "Try again" }).click();
  await expect(notice.getByRole("button", { name: "Try again" })).toBeEnabled();
  await expect(notice).toBeVisible();
  await expect(notice.getByRole("button", { name: "Use it here" })).toHaveCount(0);
  await notice.getByRole("button", { name: "Try again" }).click();
  await expect(notice).toBeHidden();
  await expect(page.getByLabel("Message")).toHaveValue("");
  await expect(page.locator(".prompt").last()).toHaveText("And in the rain?");
  expect(problems).toEqual([]);
});

test("a program that has a chat open is closed for the message once it does nothing", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.mooringRope}`);
  await page.getByLabel("Message").fill("And in the frost?");
  await page.getByRole("button", { name: "Send" }).click();
  const notice = page.getByRole("region", { name: "Open in another program" });
  await expect(notice.getByRole("button", { name: "Try again" })).toBeEnabled();
  await expectNoSidewaysScroll(page);
  await notice.getByRole("button", { name: "Use it here" }).click();
  await expect(notice).toBeHidden();
  await expect(page.locator(".prompt").last()).toHaveText("And in the frost?");
  expect(problems).toEqual([]);
});

test("a chat that another program writes to grows while it is open", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.stormLog}`);
  await expect(page.getByText("The last line says the wind turned west at four.")).toBeInViewport({ timeout: 15_000 });
  expect(problems).toEqual([]);
});

test("a session that is found by a refresh is opened, and a newer copy takes the place of the old one", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Refresh chats from outside jdesk" }).click();
  await page.getByRole("link", { name: /Gull counts/ }).click();
  await expect(page.getByText("There are 23, and one may be a tern.")).toBeVisible();

  await page.goto(`/chat/${chatIDs.sailPattern}`);
  await expect(page.locator(".prompt")).toHaveCount(2);
  await page.getByRole("button", { name: "Bring it in" }).click();
  await expect(page.getByText("The second sail is half as wide")).toBeVisible();
  await expect(page.locator(".prompt")).toHaveCount(3);
  await expect(page.getByRole("button", { name: "Bring it in" })).toBeHidden();
  expect(problems).toEqual([]);
});

test("a word is searched for, and a result opens at its place far above the loaded page", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Search" }).click();
  const field = page.getByRole("combobox", { name: "Search" });
  await expect(field).toBeFocused();
  await field.fill("check the name of station 12.");
  const messages = page.getByRole("listbox", { name: "Messages" }).getByRole("option");
  await expect(messages.locator("mark").first()).toHaveText("Check the name of station 12.");
  await expectNoSidewaysScroll(page);
  await messages.first().click();
  await expect(page.locator(".prompt[data-wanted]")).toHaveText("Check the name of station 12.");
  await expect(page.locator(".prompt[data-wanted]")).toBeInViewport();

  await page.goBack();
  await field.fill("Search sendAlert");
  await expect(page.getByText("No matches")).toBeVisible();
  await field.fill("Found 3 callers");
  await messages.click();
  await expect(page.getByRole("paragraph").filter({ hasText: "Found 3 callers:" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Find callers/ })).toBeInViewport();
  expect(problems).toEqual([]);
});

test("Ctrl K opens the search, the keys choose and open a row, and the way back brings the search with it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/desk");
  await expect(page.getByRole("region", { name: "Chats" }).getByRole("link").first()).toBeVisible();
  await page.keyboard.press("Control+k");
  await expect(page).toHaveURL("/search");
  const field = page.getByRole("combobox", { name: "Search" });
  await expect(field).toBeFocused();
  const results = page.locator("#search-results");
  const chosen = results.getByRole("option", { selected: true });
  await expect(results.getByRole("listbox", { name: "Recent" }).getByRole("option").first()).toBeVisible();
  await expect(chosen).toHaveCount(0);

  await field.fill("the");
  const messagesKind = page.getByRole("button", { name: /^Messages \d+$/ });
  await messagesKind.click();
  const messages = results.getByRole("listbox", { name: "Messages" }).getByRole("option");
  await expect(messages.first()).toBeVisible();
  const shown = await messages.count();
  await page.getByRole("button", { name: /^Agent/ }).click();
  await page.getByRole("menuitemradio", { name: "Codex" }).click();
  await expect.poll(() => messages.count()).toBeLessThan(shown);
  await expect(messagesKind).toHaveText(`Messages ${await messages.count()}`);
  await page.getByRole("button", { name: /^Time/ }).click();
  await page.getByRole("menuitemradio", { name: "Last year" }).click();
  await expect(page).toHaveURL("/search?text=the&kind=messages&agent=codex&time=year");

  await page.keyboard.press("Control+k");
  await expect(field).toBeFocused();
  await expect(chosen).toHaveAttribute("id", (await messages.first().getAttribute("id")) ?? "");
  await field.press("ArrowDown");
  const second = (await messages.nth(1).getAttribute("id")) ?? "";
  await expect(chosen).toHaveAttribute("id", second);
  await expect(field).toHaveAttribute("aria-activedescendant", second);
  await field.press("Enter");
  await expect(page).toHaveURL(/\/chat\/.*message=/);
  await page.goBack();
  await expect(field).toHaveValue("the");
  await expect(page.getByRole("button", { name: "Agent: Codex" })).toBeVisible();
  await expect(messagesKind).toHaveAttribute("aria-pressed", "true");
  await field.press("Escape");
  await expect(field).toHaveValue("");
  await expect(page).toHaveURL("/search?kind=messages&agent=codex&time=year");

  // Enter comes before the answer, while the messages of the last text are still there.
  await page.goto("/search?text=the&kind=messages");
  await expect(messages.first()).toBeVisible();
  await field.fill("Found 3 callers");
  await field.press("Enter");
  await expect(page.getByRole("region", { name: "Subagents of this turn" })).toContainText("Found 3 callers:");
  expect(problems).toEqual([]);
});

test("an artefact is found by its name, also when the messages can't be searched", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.routeWebSocket("/api", socket => {
    const helper = socket.connectToServer();
    helper.onMessage(message => socket.send(String(message).replace(/"search\.find",?/, "")));
  });
  await page.goto(`/search?text=${alertPath}`);
  await expect(page.getByRole("option")).toHaveCount(1);
  await expect(page.getByRole("button", { name: /^Messages/ })).toHaveCount(0);
  await page.getByRole("combobox", { name: "Search" }).press("Enter");
  await expect(page).toHaveURL(/artefact=/);
  await expect(page.getByRole("article", { name: alertPath })).toBeVisible();
  expect(problems).toEqual([]);
});

test("a search snippet and a session's title with a script in them are shown as text and run nothing", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("nav").getByText(hostileSessionTitle)).toBeVisible();
  await page.goto("/search?text=sheet+too.");
  const results = page.locator("#search-results");
  await expect(results.getByRole("listbox", { name: "Messages" }).getByRole("option")).toContainText(`<img src="x" onerror="document.title='run'">`);
  await expect(results.locator("img:not([src*='/_app/immutable/']), script")).toHaveCount(0);
  await page.getByRole("combobox", { name: "Search" }).fill("Kites");
  await expect(results.getByText(hostileSessionTitle)).toBeVisible();
  await expect(results.locator("img:not([src*='/_app/immutable/']), script")).toHaveCount(0);
  await results.getByText(hostileSessionTitle).click();
  await expect(page.getByRole("heading", { name: hostileSessionTitle })).toBeVisible();
  await expect(page.locator("main img, main script")).toHaveCount(0);
  await expect(page).toHaveTitle(/ · jdesk$/);
  expect(problems).toEqual([]);
});

test("a chat is archived, restored and then deleted for good", async ({ page }) => {
  const choose = async (item: string) => {
    await page.getByRole("button", { name: "Chat menu" }).click();
    await page.getByRole("menuitem", { name: item }).click();
  };
  const inList = page.getByRole("region", { name: "Chats" }).getByRole("link", { name: /Lantern glass/ });
  await page.goto(`/chat/${chatIDs.lanternGlass}`);
  await choose("Archive");
  await expect(page.getByRole("region", { name: "Archived." })).toBeVisible();
  await page.goto("/");
  await expect(page.getByRole("region", { name: "Chats" }).getByRole("link").first()).toBeVisible();
  await expect(inList).toHaveCount(0);

  await page.getByRole("link", { name: "Archive" }).click();
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Restore Lantern glass" }).click();
  await expect(page.getByText("Lantern glass").locator("visible=true")).toHaveCount(0);
  await page.getByRole("link", { name: "Chats" }).click();
  await inList.click();
  await choose("Delete");
  const question = page.getByRole("dialog", { name: "Delete “Lantern glass”?" });
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".prompt").first()).toBeVisible();
  await choose("Delete");
  await question.getByRole("button", { name: "Delete" }).click();
  await expect(page).toHaveURL("/");
  await expect(inList).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("region", { name: "Chats" }).getByRole("link").first()).toBeVisible();
  await expect(inList).toHaveCount(0);
  expect(problems).toEqual([]);
});

test("the set-up check names what differs between the agents", async ({ page }) => {
  await page.goto("/set-up");
  await expect(page).toHaveURL("/settings#set-up");
  await expect(page.getByRole("region", { name: "Differences" })).toContainText("Missing in Codex and Antigravity");
  await expect(page.getByText("An agent may keep a token from jdesk in its own files.")).toBeVisible();
  await expectNoSidewaysScroll(page);
  expect(problems).toEqual([]);
});
