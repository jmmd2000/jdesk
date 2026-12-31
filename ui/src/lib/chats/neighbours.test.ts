import { expect, test } from "vitest";
import { chatRow } from "$lib/messages/testRows";
import type { ChatRow } from "$lib/messages/rows";
import type { ChatGroup } from "./groups";
import { listEntries } from "./listEntries";
import { neighbourEntry, nextWaitingEntry } from "./neighbours";

function group(key: string, chats: Partial<ChatRow>[]): ChatGroup {
  const entries = chats.flatMap(chat => listEntries([chatRow(chat)], []));
  return { key, label: key, needsAnswer: false, isCounted: false, entries };
}

const groups = [group("garden", [{ id: "beans" }, { id: "peas", state: "question" }]), group("barn", [{ id: "roof", state: "approval" }, { id: "door" }]), group("mill", [{ id: "wheel" }])];

test("the next and the previous chat follow the list across its groups, and stop at its ends", () => {
  const next = (id: string) => neighbourEntry(groups, [], id, 1)?.id;
  const previous = (id: string) => neighbourEntry(groups, [], id, -1)?.id;
  expect(["beans", "peas", "roof", "door", "wheel"].map(next)).toEqual(["peas", "roof", "door", "wheel", undefined]);
  expect(["beans", "peas", "roof", "door", "wheel"].map(previous)).toEqual([undefined, "beans", "peas", "roof", "door"]);
});

test("a folded group is passed over, also from inside it", () => {
  expect(neighbourEntry(groups, ["barn"], "peas", 1)?.id).toBe("wheel");
  expect(neighbourEntry(groups, ["barn"], "wheel", -1)?.id).toBe("peas");
  expect(neighbourEntry(groups, ["barn"], "roof", 1)?.id).toBe("wheel");
  expect(neighbourEntry(groups, ["barn"], "door", -1)?.id).toBe("peas");
  expect(neighbourEntry(groups, ["mill"], "door", 1)).toBeUndefined();
});

test("with no chat of the list open, the ends of the list are next", () => {
  expect(neighbourEntry(groups, [], undefined, 1)?.id).toBe("beans");
  expect(neighbourEntry(groups, [], "archived", -1)?.id).toBe("wheel");
});

test("the next chat that needs an answer comes after the open one, then from the top, and is never the open one", () => {
  expect(nextWaitingEntry(groups, undefined)?.id).toBe("peas");
  expect(nextWaitingEntry(groups, "peas")?.id).toBe("roof");
  expect(nextWaitingEntry(groups, "wheel")?.id).toBe("peas");
  expect(nextWaitingEntry([group("barn", [{ id: "roof", state: "approval" }, { id: "door" }])], "roof")).toBeUndefined();
});
