import { expect, type Page } from "@playwright/test";
import { expectIdle, startChat, test } from "./page";

// What goes wrong in a page is in the helper's log, without a word of a chat.

const marker = "garnet-heron";

/** Throws an error that nothing catches, `times` times. */
async function throwErrors(page: Page, times: number): Promise<void> {
  await page.evaluate(
    ([text, count]) => {
      const fail = () => {
        throw new TypeError(`${text} is not a function`);
      };
      for (let time = 0; time < count; time++) setTimeout(fail);
      void Promise.reject(new Error(text));
    },
    [marker, times] as const
  );
}

test("a stylesheet that does not load is in the log with its name", async ({ page, helper, problems }) => {
  await page.route("**/*.css", route => route.abort());
  await page.reload();
  await expect.poll(() => helper.readLog()).toMatch(/warn page \/: a style did not load, \/_app\/immutable\/assets\/[\w.-]+\.css[ ,]/);
  expect(problems.length).toBeGreaterThan(0);
  problems.length = 0;
});

test("a page that could not start is in the log once one has", async ({ page, helper, problems }) => {
  await page.route("**/_app/immutable/**/*.js", route => route.abort());
  await page.reload();
  // The page loads itself again once, and only then has this button.
  await expect(page.getByRole("button", { name: "Reload" })).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem("start_problems"))).not.toBeNull();
  expect(helper.readLog()).not.toContain("warn page");
  await page.unroute("**/_app/immutable/**/*.js");
  await page.reload();
  await expect.poll(() => helper.readLog()).toMatch(/warn page \/: a script did not load, \/_app\/immutable\/.+\.js/);
  await expect.poll(() => helper.readLog()).toContain("the page could not start, TypeError");
  problems.length = 0;
});

test("errors that come while the helper is away are in the log after it is back, once with a count and with no text of the chat", async ({ page, helper, problems }) => {
  await startChat(page, helper.makePlainFolder(marker), marker);
  await expectIdle(page);
  await helper.crashAndStart(() => throwErrors(page, 200));
  await expect.poll(() => helper.readLog(), { timeout: 20_000 }).toContain('warn page /chat: an error that nothing caught, TypeError "is not a function", 200 times');
  await expect.poll(() => helper.readLog()).toContain("warn page /chat: a promise that nothing caught, Error (");
  await expect.poll(() => helper.readLog()).toMatch(/warn page \/chat: connected again after \d+ ms/);
  expect(helper.readLog()).not.toContain(marker);
  problems.length = 0;
});
