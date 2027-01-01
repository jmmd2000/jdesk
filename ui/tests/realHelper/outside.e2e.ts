import { expect } from "@playwright/test";
import type { RealHelper } from "./helper";
import { expectIdle, send, test } from "./page";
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

/** The chat on screen is looked through every two seconds. The first of three may have begun before this, so two are whole. */
async function expectTwoMoreReads(helper: RealHelper, sessionID: string): Promise<void> {
  const before = helper.countReads(sessionID);
  await expect.poll(() => helper.countReads(sessionID), { timeout: 20_000 }).toBeGreaterThanOrEqual(before + 3);
}

test("a chat from a terminal grows on screen, goes on in its own session once that is closed there, and then in a copy", async ({ page, helper }) => {
  const session = lakeSession(helper, "claude");
  writeSession(helper, session);
  await page.getByRole("button", { name: "Refresh chats from outside jdesk" }).click();
  await page
    .getByRole("region", { name: "Chats" })
    .getByRole("link", { name: /Lake depths/ })
    .click();
  await expect(page.getByText("Nine metres at the pier.")).toBeVisible();

  session.updates.push(messageChunk("user", "3", "In winter too?"), messageChunk("agent", "4", "Ten metres then."));
  writeSession(helper, session);
  await expect(page.getByText("Ten metres then.")).toBeVisible();

  helper.setOpenSessions(["lake"]);
  await page.getByLabel("Message").fill("And at the reeds?");
  await page.getByRole("button", { name: "Send" }).click();
  const notice = page.getByRole("region", { name: "Open in another program" });
  await expect(notice).toBeVisible();
  helper.setOpenSessions([]);
  await notice.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByText("Two metres.").first()).toBeVisible();
  await expectIdle(page);
  await expectTwoMoreReads(helper, "lake");
  await expect(page.locator(".prompt")).toHaveText(["How deep is the lake?", "In winter too?", "And at the reeds?"]);
  await expect(page.getByText("Two metres.")).toHaveCount(1);
  await expect(page.locator(".segment")).toHaveCount(1);

  await page.getByRole("button", { name: "Chat menu" }).click();
  await page.getByRole("menuitem", { name: "Continue in a copy" }).click();
  await expect(page.locator(".segment").last()).toContainText("Continued in a copy");
  await send(page, "And at the reeds?");
  await expect(page.locator(".prompt")).toHaveText(["How deep is the lake?", "In winter too?", "And at the reeds?", "And at the reeds?"]);
  await expectIdle(page);

  await page.goto("/search?text=ten+metres");
  await expect(page.locator("mark").first()).toHaveText(/ten/i);
});

test("the messages of a chat show at once, while the rest of it is read", async ({ page, helper }) => {
  const session = lakeSession(helper, "claude");
  session.updates.splice(1, 0, { sessionUpdate: "tool_call", toolCallId: "sound", title: "Sound the depth", kind: "other", status: "completed" });
  writeSession(helper, session);
  await page.getByRole("button", { name: "Refresh chats from outside jdesk" }).click();
  // The helper reads the messages of each session in the background, and it is a chat then.
  const link = page.getByRole("region", { name: "Chats" }).getByRole("link", { name: /Lake depths/ });
  await expect(link).toHaveAttribute("href", /^\/chat\//);

  writeSession(helper, { ...session, is_broken: true });
  await link.click();
  await expect(page.locator(".scroller .column")).toHaveCSS("opacity", "1", { timeout: 2_000 });
  await expect(page.getByText("Nine metres at the pier.")).toBeVisible();
  await expect(page.getByText("Reading the rest of the chat")).toBeVisible();
  writeSession(helper, session);
  await expect(page.getByRole("button", { name: "Used 1 other tool" })).toBeVisible();
  await expect(page.getByText("Reading the rest of the chat")).toHaveCount(0);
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

  // The helper looks once more when a chat is opened. A change that comes before that is brought in with no question, and the next one is not.
  const bringIn = page.getByRole("button", { name: "Bring it in" });
  await expect(async () => {
    const question = `And after ${session.updates.length} days?`;
    session.updates.push(messageChunk("user", question, question));
    writeSession(helper, { ...session, updated_at: `2026-12-30T1${session.updates.length}:00:00Z` });
    await refresh.click();
    await expect(bringIn).toBeVisible({ timeout: 3_000 });
  }).toPass();
  await bringIn.click();
  await expect(page.locator(".prompt")).toHaveCount(session.updates.length - 1);
  await expect(page.getByRole("button", { name: "Bring it in" })).toBeHidden();
});
