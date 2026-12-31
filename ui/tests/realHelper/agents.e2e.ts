import { expect } from "@playwright/test";
import { test } from "./page";

// What the agents offer before the first chat.

test("a new chat has models to pick from before any agent has had a chat", async ({ page }) => {
  await page.getByRole("button", { name: "New chat" }).click();
  await page.getByRole("button", { name: /^Model: SMALL/ }).click();
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitemradio", { name: "LARGE" })).toHaveCount(3, { timeout: 15_000 });
  await menu.getByRole("menuitemradio", { name: "LARGE" }).last().click();
  await expect(page.getByRole("button", { name: "Model: LARGE, Antigravity" })).toBeVisible();
  await expect(page.getByText("No chats yet").first()).toBeVisible();
});
