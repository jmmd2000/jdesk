import { expect, test } from "vitest";
import { chatRow } from "$lib/messages/testRows";
import type { ProjectRow } from "$lib/messages/rows";
import { groupChats, moveGroup } from "./groups";
import { listEntries } from "./listEntries";

/** The names of the groups, for chats of these projects with the newest first. */
function order(projectIDs: (string | null)[], placed: string[]): string[] {
  const chats = projectIDs.map((projectID, index) => chatRow({ id: `chat-${index}`, project_id: projectID, activity_change: 100 - index }));
  const findProject = (id: string | null) => (id === null ? undefined : ({ id, change: 1, name: id, path: `/srv/${id}` } as ProjectRow));
  return groupChats(listEntries(chats, []), "project", findProject, placed).map(group => group.key);
}

test("projects without a place come first by their newest chat, then those with one, and the unfiled chats last", () => {
  expect(order(["garden", null, "barn", "mill"], [])).toEqual(["garden", "barn", "mill", "unfiled"]);
  expect(order(["garden", null, "barn", "mill", "shed"], ["mill", "garden"])).toEqual(["barn", "shed", "mill", "garden", "unfiled"]);
  expect(order(["garden", null, "barn"], ["unfiled", "garden"])).toEqual(["barn", "unfiled", "garden"]);
});

test("a moved project goes in front of another or to the end, and every project shown gets a place", () => {
  const shown = ["garden", "barn", "mill"];
  expect(moveGroup([], shown, "mill", "garden")).toEqual(["mill", "garden", "barn"]);
  expect(moveGroup([], shown, "garden", null)).toEqual(["barn", "mill", "garden"]);
});

test("a project that is not shown now stays behind the one it followed", () => {
  const saved = ["attic", "garden", "cellar", "loft", "barn"];
  expect(moveGroup(saved, ["garden", "barn"], "barn", "garden")).toEqual(["attic", "barn", "garden", "cellar", "loft"]);
});

test("a chat that was handed over stands with the agent that it runs in now", () => {
  const chats = [chatRow({ id: "first", agents: ["codex", "claude"] }), chatRow({ id: "second", agents: ["claude"] })];
  const groups = groupChats(listEntries(chats, []), "agent", () => undefined, []);
  expect(groups.map(group => [group.key, group.entries.map(entry => entry.id)])).toEqual([
    ["claude", ["second"]],
    ["codex", ["first"]],
  ]);
});
