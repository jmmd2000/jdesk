import { expect } from "@playwright/test";
import { startPath } from "./fakeHelper/signIns";
import { signedOutTest as test, watchProblems } from "./page";

test("the start address signs the browser in, and its secret leaves the address", async ({ page }) => {
  const problems = watchProblems(page);
  await page.goto(startPath);
  await expect(page.getByRole("link", { name: /Tide alerts/ }).first()).toBeVisible();
  await expect(page).toHaveURL("/");
  expect(await page.evaluate(() => localStorage.getItem("page_secret"))).toMatch(/^[0-9a-f]{64}$/);
  await page.reload();
  await expect(page.getByRole("link", { name: /Tide alerts/ }).first()).toBeVisible();
  expect(problems).toEqual([]);
});

test("a browser with no cookie, or with a cookie and no secret, is told to sign in", async ({ page }) => {
  await page.goto("/desk");
  await expect(page.getByRole("region", { name: "Not signed in" })).toContainText("jdesk open");
  await page.goto(startPath);
  await expect(page.getByRole("link", { name: /Tide alerts/ }).first()).toBeVisible();
  await page.evaluate(() => localStorage.clear());
  await page.goto("/desk");
  await expect(page.getByRole("region", { name: "Not signed in" })).toContainText("jdesk open");
});
