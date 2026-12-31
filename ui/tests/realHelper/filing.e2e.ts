import { expect } from "@playwright/test";
import { expectIdle, startChat, test } from "./page";
import { ends, says } from "./script";

// Archiving, restoring and deleting a chat in the real helper.

test("a chat is archived, restored and deleted, in every window", async ({ page, context, helper }) => {
  const folder = helper.makeFolder("cellar", { prompts: { "Count the jars.": [says("Forty."), ends()] } });
  await startChat(page, folder, "Count the jars.");
  await expectIdle(page);
  const other = await context.newPage();
  await other.goto("/");
  const listed = page.getByRole("region", { name: "Chats" }).getByRole("link");
  await expect(listed).toHaveCount(1);

  const menu = async (item: string) => {
    await page.getByRole("button", { name: "Chat menu" }).click();
    await page.getByRole("menuitem", { name: item }).click();
  };
  await menu("Archive");
  await expect(listed).toHaveCount(0);
  await expect(page.getByLabel("Message")).toHaveCount(0);
  await page.goto("/archive");
  await page.locator("main").getByRole("link", { name: "New chat" }).click();
  await expect(page.getByText("Forty.")).toBeVisible();
  await menu("Restore");
  await expect(listed).toHaveCount(1);

  await menu("Delete");
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(listed).toHaveCount(0);
  await expect(other.getByRole("region", { name: "Chats" }).getByRole("link")).toHaveCount(0);
});
