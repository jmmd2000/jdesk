import { expect, test } from "vitest";
import { chatRow } from "$lib/messages/testRows";
import type { ChatRow } from "$lib/messages/rows";
import { chatStates, finishedChats } from "./finished";

const states = (chats: Record<string, ChatRow["state"]>) => chatStates(Object.entries(chats).map(([id, state]) => chatRow({ id, state })));

test("a chat has finished when its turn ended, however it was busy, and only once", () => {
  const before = states({ working: "working", stopping: "stopping", asked: "approval", idle: "idle", goesOn: "question" });
  const now = states({ working: "idle", stopping: "idle", asked: "idle", idle: "idle", goesOn: "working" });
  expect(finishedChats(before, now, undefined)).toEqual(["working", "stopping", "asked"]);
  expect(finishedChats(now, now, undefined)).toEqual([]);
});

test("the open chat, and chats that were just loaded, have not finished", () => {
  expect(finishedChats(states({ open: "working" }), states({ open: "idle" }), "open")).toEqual([]);
  expect(finishedChats(states({}), states({ first: "idle", old: "idle" }), undefined)).toEqual([]);
});
