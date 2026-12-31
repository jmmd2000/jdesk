import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { expectNoSidewaysScroll, watchProblems, test } from "./page";

// The map of a turn's subagents, which needs a wide screen.

/** What went wrong in the page. */
let problems: string[];

test.use({ viewport: { width: 1500, height: 900 } });

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

test("a card of the map opens its subagent, and the picked view is there after a reload", async ({ page }) => {
  await page.goto(`/chat/${chatIDs.manySubagents}`);
  const subagents = page.getByRole("region", { name: "Subagents of this turn" });
  const parent = subagents.getByRole("button", { name: /Write the sender tests/ });
  const nested = subagents.getByRole("button", { name: /List the edge cases/ });
  const [parentBox, nestedBox] = [await parent.boundingBox(), await nested.boundingBox()];
  expect(nestedBox?.y).toBe(parentBox?.y);
  expect(nestedBox?.x).toBeGreaterThan((parentBox?.x ?? 0) + (parentBox?.width ?? 0));

  await nested.click();
  await expect(subagents.getByText("List the edge cases of a retry around midnight.")).toBeVisible();
  await parent.click();
  await expect(subagents.getByText("List the edge cases of a retry around midnight.")).toBeHidden();
  await expect(subagents.getByText("Cover a send that fails three times.")).toBeVisible();
  await expectNoSidewaysScroll(page);

  await subagents.getByRole("button", { name: "List", exact: true }).click();
  await page.reload();
  await expect(subagents.getByRole("listitem")).toHaveCount(5);
  await expect(subagents.getByText("Main agent")).toBeHidden();
  await subagents.getByRole("button", { name: "Map", exact: true }).click();
  await expect(subagents.getByText("Main agent")).toBeVisible();
  expect(problems).toEqual([]);
});
