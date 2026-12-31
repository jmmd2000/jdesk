import { expect, test } from "vitest";
import type { AgentSetup } from "$lib/messages/replies";
import { findDifferences } from "./differences";

function setup(columns: Partial<AgentSetup>): AgentSetup {
  return { agent: "claude", instructions: { path: "notes.md", state: "ok" }, skills: ["fold", "light"], servers: [], has_push_guard: true, ...columns };
}

test("agents that get the same server in different ways don't differ", () => {
  const own = { name: "tides", from: "agent", has_token: false } as const;
  expect(findDifferences([setup({ servers: [own] }), setup({ agent: "codex", skills: ["light", "fold"], servers: [{ ...own, from: "jdesk", has_token: true }] })])).toEqual([]);
});

test("names each agent that lacks something, and a push guard that no agent has", () => {
  const setups = [
    setup({ has_push_guard: false }),
    setup({ agent: "codex", skills: ["fold"], instructions: { path: "notes.md", state: "differs" }, has_push_guard: false }),
    setup({ agent: "antigravity", skills: ["fold"], servers: [{ name: "tides", from: "agent", has_token: false }], has_push_guard: false }),
  ];
  expect(findDifferences(setups)).toEqual([
    { kind: "instructions", name: "Instructions", problem: "differs", agents: ["codex"] },
    { kind: "guard", name: "Push guard", problem: "missing", agents: ["claude", "codex", "antigravity"] },
    { kind: "skill", name: "light", problem: "missing", agents: ["codex", "antigravity"] },
    { kind: "server", name: "tides", problem: "missing", agents: ["claude", "codex"] },
  ]);
});
