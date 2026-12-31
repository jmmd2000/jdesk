import { expect, test, type Page } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";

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
