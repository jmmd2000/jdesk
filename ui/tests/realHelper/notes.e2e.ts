import { execFileSync } from "node:child_process";
import { expect } from "@playwright/test";
import { expectIdle, startChat, test } from "./page";
import { ends, says, wait } from "./script";

// A note that the real helper has the agent write.

test("a chat gets a note, which the next chat in the project starts with", async ({ page, helper }) => {
  const note = "## Done\nForty jars are labelled.\n\n## Decided\nOne shelf for each year.\n\n## Left\nThe top shelf.";
  const folder = helper.makeFolder("cellar", { prompts: { "Count the jars.": [says("Forty."), ends()] }, other_prompts: [wait(500), says(note), ends()] });
  execFileSync("git", ["init", "--quiet", folder]);
  await startChat(page, folder, "Count the jars.");
  await expectIdle(page);

  await page.getByRole("button", { name: "Panels" }).click();
  await page.getByRole("menuitemcheckbox", { name: "Note" }).click();
  await page.keyboard.press("Escape");
  const panel = page.getByRole("region", { name: "Note" });
  await expect(panel.getByText("No note yet")).toBeVisible();
  await panel.getByRole("button", { name: "Write" }).click();
  await expect(panel.getByText("Writing")).toBeVisible();
  await expect(panel.getByRole("term")).toHaveText(["Done", "Decided", "Left"]);
  await expect(panel.getByText("Writing")).toBeHidden();
  await expect(page.locator(".prompt")).toHaveCount(1);

  await page.reload();
  await page.getByRole("button", { name: "New chat" }).click();
  await expect(page.getByRole("region", { name: "Latest note in cellar" })).toContainText("The top shelf.");
  await page.getByLabel("Message").fill("Count the jars.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.locator(".prompt")).toHaveText("Count the jars.");
  await page.locator("main").getByRole("button", { name: "Note" }).click();
  await expect(page.locator(".handover")).toContainText("One shelf for each year.");
});
