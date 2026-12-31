import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { expectNoSidewaysScroll, watchProblems, test } from "./page";

/** What went wrong in the page. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

test("the images of a message stand outside its bubble, and open over the page one after the other", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.images}`);
  const message = page.locator(".prompt").last();
  await expect(message.getByRole("img")).toHaveCount(3);
  await expect(message.locator(".card").getByRole("img")).toHaveCount(0);
  await expect(page.locator(".prompt").first().locator(".card")).toHaveCount(0);
  await expectNoSidewaysScroll(page);

  const second = message.getByRole("button", { name: "summer.png" });
  await second.click();
  const viewer = page.getByRole("dialog");
  await expect(viewer.getByRole("img", { name: "summer.png" })).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(viewer.getByRole("img", { name: "autumn.png" })).toBeVisible();
  await expect(viewer.getByRole("button", { name: "Next image" })).toBeDisabled();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  const image = viewer.getByRole("img", { name: "spring.png" });
  const width = () => image.evaluate((element: HTMLImageElement) => element.clientWidth);
  const fitted = await width();
  await image.click();
  await expect.poll(width).toBe(960);
  await image.click();
  await expect.poll(width).toBe(fitted);

  await page.keyboard.press("Escape");
  await expect(viewer).toHaveCount(0);
  await expect(second).toBeFocused();
  await second.click();
  await page.mouse.click(5, 300);
  await expect(viewer).toHaveCount(0);
  await second.click();
  await viewer.getByRole("button", { name: "Close" }).click();
  await expect(viewer).toHaveCount(0);
  expect(problems).toEqual([]);
});
