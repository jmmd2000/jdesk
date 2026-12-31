import { expect } from "@playwright/test";
import { expectIdle, send, startChat, test } from "./page";
import { ends, says } from "./script";

// A chat that goes on with another agent in the real helper.

test("a chat is handed over once the text that goes out was shown", async ({ page, helper }) => {
  const prompts = {
    "Count the jars.": [says("Forty. The JAR_TOKEN=abc123 is on the shelf."), ends()],
    "Label them.": [says("They are labelled."), ends()],
  };
  await startChat(page, helper.makeFolder("cellar", { prompts }), "Count the jars.");
  await expectIdle(page);

  await page.getByRole("button", { name: "Model: SMALL, Claude Code" }).click();
  const larger = page.getByRole("menu").getByRole("menuitemradio", { name: "LARGE" });
  // The agents are asked for their models one after the other. Codex is the first after the chat's own.
  await larger.nth(1).click({ timeout: 15_000 });
  const card = page.getByRole("region", { name: "Hand over to Codex" });
  await expect(card).toContainText("1 secret hidden");
  await expect(card).toContainText("Count the jars.");
  await expect(card).not.toContainText("abc123");
  await card.getByRole("button", { name: "Hand over" }).click();
  await expect(card).toBeHidden();
  await expect(page.getByText("Continued in Codex")).toBeVisible();
  await expect(page.getByRole("button", { name: "Model: LARGE, Codex" })).toBeVisible();

  await send(page, "Label them.");
  await expect(page.getByText("They are labelled.")).toBeVisible();
  await page.locator("main").getByRole("button", { name: "Handover" }).click();
  await expect(page.locator(".handover")).toContainText("Forty.");
  await expect(page.locator(".prompt")).toHaveText(["Count the jars.", "Label them."]);
});
