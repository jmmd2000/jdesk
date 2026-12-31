import { expect, test } from "vitest";
import { convertMode, modeOptions } from "./modes";

const offer = (...values: string[]) => values.map(value => ({ value, name: `Own ${value}` }));

test("the modes of an agent are in the shared order, and one without a shared name keeps its own", () => {
  const names = modeOptions("claude", offer("plan", "dontAsk", "bypassPermissions", "default")).map(({ value, name }) => [value, name]);
  expect(names).toEqual([
    ["default", "Ask first"],
    ["bypassPermissions", "Full access"],
    ["plan", "Plan"],
    ["dontAsk", "Own dontAsk"],
  ]);
});

test("a mode becomes the same one in another agent, and none when it isn't there", () => {
  expect(convertMode("claude", "acceptEdits", "codex")).toBe("workspace-write");
  expect(convertMode("codex", "read-only", "antigravity")).toBe("default");
  expect(convertMode("claude", "bypassPermissions", "antigravity")).toBeNull();
  expect(convertMode("claude", "dontAsk", "codex")).toBeNull();
});
