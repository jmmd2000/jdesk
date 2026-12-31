import { expect } from "@playwright/test";
import { expectIdle, send, startChat, test } from "./page";
import { ends, says, type Step } from "./script";

// The subagents of a chat in the real helper.

function state(state: string): Step {
  return { notify: { method: "session/update", params: { sessionId: "child", update: { sessionUpdate: "subagent_update", sessionId: "child", state: { state } } } } };
}

/** What goes between a subagent and the agent that started it. */
function passesOn(senderSessionId: string, recipientSessionId: string, text: string): Step {
  const content = [{ type: "text", text }];
  return { notify: { method: "session/update", params: { sessionId: "child", update: { sessionUpdate: "session_message", senderSessionId, recipientSessionId, content, messageId: text } } } };
}

test("a subagent from far above the loaded page is in the panel, and its link leads to its lane", async ({ page, helper }) => {
  const steps = [state("running"), passesOn("main", "child", "Count the **jars**."), passesOn("child", "main", "Forty jars, and two are empty."), state("idle"), says("It is done."), ends()];
  // Enough messages to fill the page that is loaded first.
  const many = Array.from({ length: 70 }, (_, index) => ({ update: { sessionUpdate: "agent_message_chunk", messageId: `m-${index}`, content: { type: "text", text: `Shelf ${index}.` } } }));
  const folder = helper.makeFolder("cellar", { prompts: { "Have the jars counted.": steps, "Name every shelf.": [...many, ends()] } });
  await startChat(page, folder, "Have the jars counted.");
  await expectIdle(page);
  await send(page, "Name every shelf.");
  await expect(page.getByText("Shelf 69.")).toBeVisible();
  await expectIdle(page);
  await page.reload();

  const card = page.getByRole("region", { name: "Subagents" }).getByRole("link");
  await expect(card).toContainText("Count the jars.");
  await expect(card).toContainText("Forty jars, and two are empty.");
  await expect(page.getByText("Have the jars counted.")).toHaveCount(0);
  await card.click();
  const lane = page.getByRole("region", { name: "Subagents of this turn" });
  await expect(lane.getByRole("button", { expanded: true })).toContainText("Count the jars.");
  await expect(lane).toBeInViewport();
});
