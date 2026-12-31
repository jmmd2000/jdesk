import { expect, test } from "vitest";
import { chatRow } from "$lib/messages/testRows";
import { pageTitle, waitingChats } from "./waiting";

test("a chat counts once while it waits for an answer, and not when it is archived", () => {
  const chats = [
    chatRow({ id: "approval", state: "approval", activity_change: 1 }),
    chatRow({ id: "question", state: "question", activity_change: 2 }),
    chatRow({ id: "archived", state: "approval", archived_at: 1 }),
    chatRow({ id: "working", state: "working" }),
    chatRow({ id: "stopping", state: "stopping" }),
    chatRow({ id: "held", queue: [{ id: "a", text: "Next", attachments: [], goes_in: false }], queue_held: true }),
  ];
  expect(waitingChats(chats).map(chat => chat.id)).toEqual(["question", "approval"]);
});

test("the page's title has a number only when a chat waits", () => {
  expect(pageTitle("Desk", 0)).toBe("Desk · jdesk");
  expect(pageTitle("Desk", 2)).toBe("(2) Desk · jdesk");
  expect(pageTitle("(3) sheds", 0)).not.toMatch(/^\(/);
  expect(pageTitle("(3) sheds", 1)).toBe("(1) (3) sheds · jdesk");
});
