import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { expectNoSidewaysScroll, watchProblems, test } from "./page";

// Diagrams and documents that a reply draws.

/** What went wrong in the page. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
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
