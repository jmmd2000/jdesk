import { expect } from "@playwright/test";
import { expectIdle, send, startChat, test } from "./page";
import { ends, says } from "./script";

// Search in the messages of the real helper.

test("a word is found in a message, and the result leads to it", async ({ page, helper }) => {
  const other_prompts = [says("Nothing to say of that."), ends()];
  const folder = helper.makeFolder("orchard", { prompts: { "Which tree first?": [says("The quince, because its **blossom** is late."), ends()] }, other_prompts });
  await startChat(page, folder, "Which tree first?");
  await expectIdle(page);
  await send(page, "And then?");
  await expect(page.getByText("Nothing to say of that.")).toBeVisible();
  await expectIdle(page);
  await page.goto("/");

  await page.getByRole("searchbox", { name: "Find" }).fill("quince blos");
  const found = page.getByRole("region", { name: "Messages" }).getByRole("link");
  await expect(found).toHaveCount(1);
  await expect(found.locator("mark")).toHaveText(["quince", "blossom"]);
  await found.click();
  await expect(page.locator("main [data-wanted]")).toContainText("The quince, because its blossom is late.");

  await page.getByRole("searchbox", { name: "Find" }).fill("quince pear");
  await expect(page.getByText("No matches")).toBeVisible();
});
