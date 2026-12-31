import { expect, test } from "vitest";
import { isKept, noFilters, readSearch, searchQuery } from "./filters";

test("a search comes back from its address as it was", () => {
  const filters = { projectID: "north & south", agent: "codex" } as const;
  expect(readSearch(new URLSearchParams(searchQuery("50% = half?", filters)))).toEqual({ text: "50% = half?", filters });
  expect(searchQuery("")).toBe("");
  expect(readSearch(new URLSearchParams("agent=nobody&project="))).toEqual({ text: "", filters: noFilters });
});

test("the filters keep a chat of the project that used the agent at any time", () => {
  const chat = { projectID: "garden", agents: ["codex", "claude"] as const };
  const kept = (filters: Partial<typeof noFilters>) => isKept({ ...chat, agents: [...chat.agents] }, { ...noFilters, ...filters });
  expect([kept({}), kept({ projectID: "garden", agent: "claude" })]).toEqual([true, true]);
  expect([kept({ projectID: "barn" }), kept({ agent: "antigravity" })]).toEqual([false, false]);
});
