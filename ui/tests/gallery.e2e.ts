import { expect } from "@playwright/test";
import { guidePath } from "./fakeHelper/artefacts";
import { openFrame, test, watchProblems } from "./page";

test.use({ previewPages: 13 });

test("every nearby web page gets its picture after a reload", async ({ page }) => {
  const problems = watchProblems(page);
  await page.setViewportSize({ width: 1440, height: 2400 });
  await page.emulateMedia({ colorScheme: null });
  await page.goto("/artefacts");
  await page.evaluate(() => localStorage.setItem("theme", "dark"));
  const pictures = page.locator('main iframe[title^="schedule-"].isLoaded');
  for (let load = 0; load < 2; load += 1) {
    await page.reload();
    await expect(pictures).toHaveCount(13);
    await expect(page.locator('main iframe[title="script-only.html"]')).toHaveCount(0);
    const picture = page.frameLocator('iframe[title="schedule-1.html"]');
    await expect(picture.getByRole("heading", { name: "Tide schedule" })).toBeVisible();
    expect({
      theme: await page.locator("html").getAttribute("data-theme"),
      frame: await page.locator('iframe[title="schedule-1.html"]').evaluate(node => getComputedStyle(node).colorScheme),
      usesDark: await picture.locator("body").evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches),
    }).toEqual({ theme: "dark", frame: "dark", usesDark: true });
  }
  await page.getByRole("link", { name: /script-only.html/ }).click();
  await expect(openFrame(page).getByText("The tide is in.")).toBeVisible();
  expect(problems).toEqual([]);
});

test("opening and closing in the gallery restores the tile after navigation", async ({ page }) => {
  await page.goto("/artefacts");
  const ordered = page.getByRole("link", { name: /schedule-\d+\.html|script-only\.html/ });
  await expect(ordered).toHaveCount(14);
  const tile = ordered.nth(12);
  const name = (await tile.locator("b").innerText()).trim();
  const next = (await ordered.nth(13).locator("b").innerText()).trim();
  await tile.scrollIntoViewIfNeeded();
  await tile.focus();
  const scroll = () =>
    tile.evaluate(element => {
      let parent = element.parentElement;
      while (parent && getComputedStyle(parent).overflowY !== "auto") parent = parent.parentElement;
      return parent?.scrollTop ?? 0;
    });
  const before = await scroll();
  expect(before).toBeGreaterThan(0);
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/artefacts\?artefact=/);
  await expect(page.getByRole("article", { name })).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("article", { name: next })).toBeVisible();
  await page.reload();
  await expect(page.getByRole("article", { name: next })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page).toHaveURL(/\/artefacts$/);
  await expect(tile).toBeFocused();
  expect(await scroll()).toBe(before);
  await tile.click();
  await expect(page.getByRole("article", { name })).toBeVisible();
  await page.goBack();
  await expect(tile).toBeFocused();
});

test("a gallery page's answers still go to the chat that made it", async ({ page }) => {
  await page.goto("/artefacts");
  const tile = page.getByRole("link", { name: new RegExp(guidePath.replace(".", "\\.")) }).first();
  await tile.click();
  await expect(page).toHaveURL(/\/artefacts\?artefact=/);
  await expect(page.getByRole("link", { name: "Open chat" })).toHaveAttribute("href", /^\/chat\//);
  await openFrame(page).getByLabel("Notes").fill("Leave the west lamp on");
  await page.getByRole("article").getByRole("button", { name: "View", exact: true }).click();
  const sending = page.getByRole("dialog").getByRole("button", { name: /^Send to / });
  await expect(sending).toHaveAttribute("aria-disabled", "false");
  await sending.click();
  await expect(sending).toBeHidden();
  await page.getByRole("link", { name: "Open chat" }).click();
  await expect(page.locator(".scroller .prompt").last()).toContainText("Leave the west lamp on");
});
