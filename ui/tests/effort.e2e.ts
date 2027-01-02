import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { test } from "./page";

test("the reported effort follows a subagent between the map, the list and its own chat", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/chat/${chatIDs.manySubagents}`);
  const lanes = page.getByRole("region", { name: "Subagents of this turn" });
  await expect(lanes.getByRole("button", { name: /Write the sender tests/ })).toContainText(", medium");
  await expect(lanes.getByText(/, low$/)).toBeVisible();
  await lanes.getByRole("button", { name: "List", exact: true }).click();
  await expect(lanes.getByRole("button", { name: /Write the sender tests/ })).toContainText(", medium");
  await expect(lanes.getByText(/, low$/)).toBeVisible();
  await page.goto("/chat/alert-tries-codex");
  await expect(page.getByRole("heading", { name: "Lint the queue" }).locator("..").getByText(/, low/)).toBeVisible();
});
