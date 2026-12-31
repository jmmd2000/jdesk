import { expect, test } from "vitest";
import { chatRow, childChat, outsideSession } from "$lib/messages/testRows";
import { listEntries } from "./listEntries";

test("marks a chat from outside until jdesk continues it, and a session until it is opened", () => {
  const chats = [
    chatRow({ id: "own", last_activity_at: 5, activity_change: 4 }),
    chatRow({ id: "read", origin: "outside", source: "read", last_activity_at: 4, activity_change: 3 }),
    chatRow({ id: "loaded", origin: "outside", source: "load", last_activity_at: 2, activity_change: 2 }),
    chatRow({ id: "continued", origin: "outside", source: "live", last_activity_at: 1, activity_change: 1 }),
  ];
  const marks = listEntries(chats, [outsideSession({ id: "listed", updated_at: 3 })]).map(entry => [entry.id, entry.mark]);
  expect(marks).toEqual([
    ["own", null],
    ["read", "outside"],
    ["listed", "unopened"],
    ["loaded", "outside"],
    ["continued", null],
  ]);
});

test("the order of the chats doesn't follow a clock that jumped back", () => {
  const chats = [chatRow({ id: "before", last_activity_at: 9, activity_change: 1 }), chatRow({ id: "after", last_activity_at: 5, activity_change: 2 })];
  expect(listEntries(chats, [outsideSession({ id: "listed", updated_at: 7 })]).map(entry => entry.id)).toEqual(["listed", "after", "before"]);
});

test("leaves out an archived chat and a child", () => {
  expect(listEntries([chatRow({ archived_at: 1 }), childChat("child")], [])).toEqual([]);
});

test("a chat is unread from the end of its turn until that is seen, and one that another program runs never is", () => {
  const seen = { activity_change: 5, seen_change: 5 };
  const news = { activity_change: 6, seen_change: 5 };
  const chats = [
    chatRow({ id: "seen", ...seen }),
    chatRow({ id: "new", ...news }),
    chatRow({ id: "working", ...news, state: "working" }),
    chatRow({ id: "asks", ...news, state: "approval" }),
    chatRow({ id: "outside", ...news, source: "read" }),
  ];
  const entries = listEntries(chats, [outsideSession({ id: "listed" })]);
  expect(entries.filter(entry => entry.isUnread).map(entry => entry.id)).toEqual(["new"]);
});
