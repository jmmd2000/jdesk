import { expect, test } from "vitest";
import { isKept, noFilters, readSearch, searchQuery } from "./filters";

test("a search comes back from its address as it was", () => {
  const wanted = { text: "50% = half?", kind: "messages", filters: { projectID: "north & south", agent: "codex", time: "month" } } as const;
  expect(readSearch(new URLSearchParams(searchQuery(wanted)))).toEqual(wanted);
  const nothing = { text: "", kind: "all", filters: noFilters } as const;
  expect(searchQuery(nothing)).toBe("");
  expect(readSearch(new URLSearchParams("agent=nobody&project=&kind=all&time=never"))).toEqual(nothing);
});

test("the filters keep a chat of the project that used the agent at any time and was active since", () => {
  const day = 24 * 60 * 60_000;
  const now = 100 * day;
  const kept = (filters: Partial<typeof noFilters>) => isKept({ projectID: "garden", agents: ["codex", "claude"], at: now - 8 * day }, { ...noFilters, ...filters }, now);
  expect([kept({}), kept({ projectID: "garden", agent: "claude", time: "month" })]).toEqual([true, true]);
  expect([kept({ projectID: "barn" }), kept({ agent: "antigravity" }), kept({ time: "week" })]).toEqual([false, false, false]);
});
