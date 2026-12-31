import { expect, test } from "vitest";
import type { ChatRows } from "$lib/data/rowStore";
import { chatRow } from "$lib/messages/testRows";
import type { MessageRow, TurnRow } from "$lib/messages/rows";
import { canDropRecalled, lastMessage, recallMessage } from "./lastMessage";

function rows(messages: Partial<MessageRow>[], kinds: Record<string, TurnRow["kind"]> = {}): ChatRows {
  const turns = new Map(Object.entries(kinds).map(([id, kind]) => [id, { id, kind } as TurnRow]));
  return { messages: messages.map(message => ({ role: "user", subagent_id: null, turn_id: "turn", text: "", ...message })), turns } as unknown as ChatRows;
}

test("the last message is the user's own with text, and one that waits comes before those that were sent", () => {
  const sent = rows(
    [
      { text: "Trim the lamp." },
      { text: "South wall", turn_id: "answer" },
      { text: "Sum it up.", turn_id: "summary" },
      { text: "Look at the rope.", subagent_id: "subagent" },
      { text: "" },
      { text: "Done.", role: "agent" },
    ],
    { turn: "prompt", answer: "answer", summary: "summary" }
  );
  expect(lastMessage(chatRow(), sent)).toBe("Trim the lamp.");
  const queue = [
    { id: "a", text: "Then the bell.", attachments: [], goes_in: false },
    { id: "b", text: "", attachments: [], goes_in: false },
  ];
  expect(lastMessage(chatRow({ queue }), sent)).toBe("Then the bell.");
  expect(lastMessage(chatRow(), rows([]))).toBeNull();
});

test("the last message comes back only in a box with no text and no files", () => {
  const empty = { text: "", hasFiles: false, isCursorAtEnd: true, recalled: null };
  expect(recallMessage(empty, "Trim the lamp.")).toBe("Trim the lamp.");
  expect(recallMessage({ ...empty, text: " " }, "Trim the lamp.")).toBeNull();
  expect(recallMessage({ ...empty, hasFiles: true }, "Trim the lamp.")).toBeNull();
});

test("the box is emptied again only while the message is as it came back", () => {
  const recalled = { text: "Trim the lamp.", hasFiles: false, isCursorAtEnd: true, recalled: "Trim the lamp." };
  expect(canDropRecalled(recalled)).toBe(true);
  expect(canDropRecalled({ ...recalled, text: "Trim the lamps." })).toBe(false);
  expect(canDropRecalled({ ...recalled, isCursorAtEnd: false })).toBe(false);
  expect(canDropRecalled({ ...recalled, hasFiles: true })).toBe(false);
  expect(canDropRecalled({ ...recalled, recalled: null })).toBe(false);
  expect(canDropRecalled({ ...recalled, text: "", recalled: "" })).toBe(false);
});
