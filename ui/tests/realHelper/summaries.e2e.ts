import { execFileSync } from "node:child_process";
import { expect } from "@playwright/test";
import { expectIdle, startChat, test } from "./page";
import { ends, says, wait, writeFolder } from "./script";

// A summary that the real helper has the summary model write.

test("a chat gets a summary, which the next chat in the project starts with", async ({ page, helper }) => {
  const summary = "## Done\nForty jars are labelled.\n\n## Decided\nOne shelf for each year.\n\n## Left\nThe top shelf.";
  const folder = helper.makeFolder("cellar", { prompts: { "Count the jars.": [says("Forty."), ends()] } });
  // What an agent does in a session of no chat.
  writeFolder(helper.home, ".", { prompts: {}, other_prompts: [wait(500), says(summary), ends()] });
  execFileSync("git", ["init", "--quiet", folder]);
  await startChat(page, folder, "Count the jars.");
  await expectIdle(page);
  const chatAddress = page.url();
  await page.getByRole("link", { name: "Settings" }).click();
  await page
    .getByRole("region", { name: "Summaries" })
    .getByRole("button", { name: /^Model/ })
    .click();
  await page.getByRole("menuitemradio", { name: "LARGE" }).first().click();
  await page.goto(chatAddress);
  await expect(page.getByText("Forty.")).toBeVisible();

  await page.getByRole("button", { name: "Panels" }).click();
  await page.getByRole("menuitemcheckbox", { name: "Summary" }).click();
  await page.keyboard.press("Escape");
  const panel = page.getByRole("region", { name: "Summary" });
  await expect(panel.getByText("No summary yet")).toBeVisible();
  await panel.getByRole("button", { name: "Write" }).click();
  await expect(panel.getByText("Writing")).toBeVisible();
  await expect(panel.getByRole("term")).toHaveText(["Done", "Decided", "Left"]);
  await expect(panel.getByText("Writing")).toBeHidden();
  await expect(page.locator(".prompt")).toHaveCount(1);

  await page.reload();
  await page.getByRole("button", { name: "New chat" }).click();
  const card = page.getByRole("region", { name: "Summary of cellar" });
  await expect(card.getByText("1 chat with newer turns")).toBeVisible();
  await card.getByRole("button", { name: "Update" }).click();
  await expect(card).toContainText("The top shelf.");
  await expect(card.getByRole("link")).toHaveCount(2);
  await page.getByLabel("Message").fill("Count the jars.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.locator(".prompt")).toHaveText("Count the jars.");
  await page.locator("main").getByRole("button", { name: "Summary" }).click();
  await expect(page.locator(".handover")).toContainText("One shelf for each year.");
});
