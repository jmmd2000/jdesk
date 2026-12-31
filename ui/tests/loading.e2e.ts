import { expect } from "@playwright/test";
import { test, watchProblems } from "./page";

test.use({ contextOptions: { reducedMotion: "no-preference" }, viewport: { width: 1440, height: 900 } });

test("the messages are in full view once a chat has loaded, in a style that was picked before a reload", async ({ page }) => {
  const problems = watchProblems(page);
  await page.goto("/settings");
  await page.getByRole("group", { name: "Loading a chat" }).getByRole("button", { name: "Tide", exact: true }).click();
  await page.reload();
  await expect(page.getByRole("button", { name: "Tide", exact: true })).toHaveAttribute("aria-pressed", "true");

  // The fake helper takes long enough for each history that the loading state shows.
  await page.routeWebSocket("**/api", socket => {
    const helper = socket.connectToServer();
    helper.onMessage(message => void setTimeout(() => socket.send(message), 250));
  });
  await page.goto("/");
  await page
    .getByRole("region", { name: "Chats" })
    .getByRole("link", { name: /Signal path/ })
    .click();
  const column = page.locator(".scroller .column");
  await expect(column).toHaveCSS("opacity", "0");
  await expect(page.locator("main canvas")).toHaveCount(0);
  await expect(column).toHaveCSS("opacity", "1");
  await expect(column).toHaveCSS("clip-path", "none");
  expect(problems).toEqual([]);
});
