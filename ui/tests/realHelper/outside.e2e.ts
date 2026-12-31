import { expect } from "@playwright/test";
import type { RealHelper } from "./helper";
import { send, test } from "./page";
import { ends, messageChunk, says, type Session } from "./script";

// Chats that another program started, with the real helper. Every session is made up.

function lakeSession(helper: RealHelper, agent: string): Session {
  const updates = [messageChunk("user", "1", "How deep is the lake?"), messageChunk("agent", "2", "Nine metres at the pier.")];
  return { id: "lake", agent, folder: helper.makePlainFolder("lake"), title: "Lake depths", updated_at: "2026-12-30T10:00:00Z", updates };
}

function writeSession(helper: RealHelper, session: Session): void {
  const prompts = { "And at the reeds?": [says("Two metres."), ends()] };
  helper.writeUsualScript({ prompts, reads_sessions: ["claude"], sessions: [session] });
}

test("a chat from a terminal is read, grows on screen and goes on in a copy", async ({ page, helper }) => {
  const session = lakeSession(helper, "claude");
  writeSession(helper, session);
  await page.getByRole("button", { name: "Refresh chats from outside jdesk" }).click();
  await page
    .getByRole("region", { name: "Chats" })
    .getByRole("link", { name: /Lake depths/ })
    .click();
  await expect(page.getByText("Nine metres at the pier.")).toBeVisible();
  await expect(page.getByRole("region", { name: "Read-only." })).toContainText("Started in Claude Code, outside jdesk.");
  await expect(page.getByLabel("Message")).toHaveCount(0);

  session.updates.push(messageChunk("user", "3", "In winter too?"), messageChunk("agent", "4", "Ten metres then."));
  writeSession(helper, session);
  await expect(page.getByText("Ten metres then.")).toBeVisible();

  await page.getByRole("button", { name: "Continue in a copy" }).click();
  await expect(page.locator(".segment").last()).toContainText("Continued in a copy");
  await send(page, "And at the reeds?");
  await expect(page.getByText("Two metres.")).toBeVisible();
  await expect(page.locator(".prompt")).toHaveText(["How deep is the lake?", "In winter too?", "And at the reeds?"]);

  await page.getByRole("searchbox", { name: "Find" }).fill("ten metres");
  await expect(page.locator("mark").first()).toHaveText(/ten/i);
});

test("a chat that has to be loaded is brought in when it is opened, and again once it has changed", async ({ page, helper }) => {
  const session = lakeSession(helper, "antigravity");
  writeSession(helper, session);
  const refresh = page.getByRole("button", { name: "Refresh chats from outside jdesk" });
  await refresh.click();
  await page
    .getByRole("region", { name: "Chats" })
    .getByRole("link", { name: /Lake depths/ })
    .click();
  await expect(page.getByText("Nine metres at the pier.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Bring it in" })).toHaveCount(0);

  session.updates.push(messageChunk("user", "3", "In winter too?"));
  writeSession(helper, { ...session, updated_at: "2026-12-30T11:00:00Z" });
  await refresh.click();
  await page.getByRole("button", { name: "Bring it in" }).click();
  await expect(page.locator(".prompt")).toHaveText(["How deep is the lake?", "In winter too?"]);
  await expect(page.getByRole("button", { name: "Bring it in" })).toBeHidden();
});
