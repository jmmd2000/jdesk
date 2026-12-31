import { expect } from "@playwright/test";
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
  await notice.getByRole("button", { name: "Try again" }).click();
  await expect(notice).toBeHidden();
  await expect(page.getByLabel("Message")).toHaveValue("");
  await expect(page.locator(".prompt").last()).toHaveText("And in the rain?");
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
  await page.getByLabel("Find").fill("station 12");
  await expect(page.locator("mark").first()).toHaveText("Station 12");
  await expectNoSidewaysScroll(page);
  await page.getByRole("link", { name: /^You .* Check the name of station 12\./ }).click();
  await expect(page.getByText("Check the name of station 12.")).toBeInViewport();
  await expect(page.locator(".prompt[data-wanted]")).toHaveText("Check the name of station 12.");

  await page.getByRole("link", { name: "Chats" }).click();
  await page.getByLabel("Find").fill("Search sendAlert");
  await expect(page.getByText("No matches")).toBeVisible();
  await page.getByLabel("Find").fill("Found 3 callers");
  await page.getByRole("region", { name: "Messages" }).getByRole("link").click();
  await expect(page.getByText("Found 3 callers:")).toBeVisible();
  await expect(page.getByRole("button", { name: /Find callers/ })).toBeInViewport();
  expect(problems).toEqual([]);
});

test("Enter in Find opens the search page with the text, and its filters and text are in the address", async ({ page }) => {
  await page.goto("/desk");
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.getByLabel("Find").fill("the bell");
  await expect(page.getByRole("link", { name: "Open in search" })).toBeVisible();
  await page.getByLabel("Find").press("Enter");
  await expect(page).toHaveURL("/search?text=the+bell");
  await expect(page.getByLabel("Find")).toHaveValue("");
  const field = page.getByRole("searchbox", { name: "Search" });
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("the bell");
  const chats = page.locator("main").getByRole("article");
  await expect(chats.first().locator("mark").first()).toHaveText(/the bell/i);
  const all = await chats.count();

  await page.getByRole("button", { name: /^Agent/ }).click();
  await page.getByRole("menuitemradio", { name: "Codex" }).click();
  await expect.poll(() => chats.count()).toBeLessThan(all);
  await page.getByRole("button", { name: /^Project/ }).click();
  await page.getByRole("menuitemradio", { name: "orchard" }).click();
  await expect(page.locator("main").getByText("No matches")).toBeVisible();
  await page.getByRole("button", { name: /^Project/ }).click();
  await page.getByRole("menuitemradio", { name: "All projects" }).click();

  await field.pressSequentially(" ");
  await field.fill("the lamp");
  await expect(page).toHaveURL("/search?text=the+lamp&agent=codex");
  await chats.first().getByRole("link").first().click();
  await expect(page).toHaveURL(/message=/);
  await page.goBack();
  await expect(field).toHaveValue("the lamp");
  await expect(page.getByRole("button", { name: "Agent: Codex" })).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await expectNoSidewaysScroll(page);
  expect(problems).toEqual([]);
});

test("a search snippet and a session's title with a script in them are shown as text and run nothing", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("nav").getByText(hostileSessionTitle)).toBeVisible();
  const results = page.locator("[data-results]");
  await page.getByLabel("Find").fill("sheet too.");
  await expect(results.getByRole("region", { name: "Messages" }).getByRole("link")).toContainText(`<img src="x" onerror="document.title='run'">`);
  await expect(page.locator("nav img:not([src*='/_app/immutable/']), nav script")).toHaveCount(0);
  await page.getByLabel("Find").fill("Kites");
  await expect(results.getByText(hostileSessionTitle)).toBeVisible();
  await expect(page.locator("nav img:not([src*='/_app/immutable/']), nav script")).toHaveCount(0);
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
  await expect(page.getByRole("region", { name: "Differences" })).toContainText("Missing in Codex and Antigravity");
  await expect(page.getByText("An agent may keep a token from jdesk in its own files.")).toBeVisible();
  await expectNoSidewaysScroll(page);
  expect(problems).toEqual([]);
});
