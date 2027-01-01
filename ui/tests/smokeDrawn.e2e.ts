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

test("the highlighter is fetched when the first known code fence is drawn", async ({ page }) => {
  const requests: string[] = [];
  page.on("request", request => {
    if (/\/_app\/immutable\/workers\/codeWorker-[^/]+\.js$/.test(new URL(request.url()).pathname)) requests.push(request.url());
  });

  await page.goto(`/chat/${chatIDs.long}`);
  await expect(page.getByText("Station 60 is spelled the same in both lists.")).toBeVisible();
  expect(requests).toHaveLength(0);

  await page.goto(`/chat/${chatIDs.diagrams}`);
  await expect(page.locator("pre .hljs-keyword").first()).toHaveText("function");
  expect(requests).toHaveLength(1);
  expect(problems).toEqual([]);
});
