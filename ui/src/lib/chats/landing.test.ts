import { expect, test } from "vitest";
import type { MessageRow } from "$lib/messages/rows";
import { findLanding } from "./landing";
import { messageItems } from "./messageItems";

function message(id: string, position: number, columns: Partial<MessageRow> = {}): MessageRow {
  return { id, change: 1, turn_id: "turn", chat_id: "chat", position, role: "agent", subagent_id: null, text: id, attachments: [], final: true, ...columns };
}

const messages = [
  message("prompt", 1, { role: "user" }),
  message("inside", 2, { subagent_id: "explorer" }),
  message("thought", 3, { role: "thought" }),
  message("reply", 4),
  message("summary", 5, { turn_id: "summary" }),
];
const items = messageItems(messages.filter(({ id }) => id !== "inside" && id !== "summary"));

test("a message lands on itself, in its subagent's lane, or on the nearest one before it that is drawn", () => {
  expect(findLanding(items, messages, "reply")).toEqual({ itemKey: "reply" });
  expect(findLanding(items, messages, "inside")).toEqual({ laneID: "explorer" });
  expect(findLanding(items, messages, "thought")).toEqual({ itemKey: "thought" });
  expect(findLanding(items, messages, "summary")).toEqual({ itemKey: "reply" });
});

test("a message with nothing drawn before it lands at the top, and one that is not loaded lands nowhere", () => {
  expect(findLanding(items.slice(1), messages, "prompt")).toEqual({ itemKey: "thought" });
  expect(findLanding(items, messages.slice(1), "prompt")).toBeNull();
});
