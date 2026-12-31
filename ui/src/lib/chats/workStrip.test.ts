import { expect, test } from "vitest";
import type { ToolCallRow } from "$lib/messages/rows";
import { workBlocks, workTime } from "./workStrip";

function call(kind: string, start: number, end: number | null): ToolCallRow {
  return { kind, started_at: start, ended_at: end } as ToolCallRow;
}

test("a slow call is wider than a fast one, and a very slow one stops growing", () => {
  const [fast, slow, slowest, longer] = workBlocks([call("read", 0, 100), call("execute", 0, 9_000), call("execute", 0, 3_600_000), call("execute", 0, 7_200_000)], 0);
  expect(slow.weight).toBeGreaterThan(fast.weight);
  expect(slowest.weight).toBe(longer.weight);
});

test("a call that runs grows with the clock", () => {
  const at = (now: number) => workBlocks([call("execute", 0, null)], now)[0];
  expect(at(16_000).weight).toBeGreaterThan(at(1_000).weight);
  expect(at(1_000).isRunning).toBe(true);
});

test("a long list joins the neighbours of one kind and keeps the order", () => {
  const calls = [...Array.from({ length: 30 }, () => call("read", 0, 100)), call("edit", 0, 100), call("read", 0, 100)];
  expect(workBlocks(calls, 0).map(block => block.work)).toEqual(["read", "edit", "read"]);
});

test("without times every call is as wide and none runs", () => {
  const blocks = workBlocks([call("read", 0, 0), call("execute", 0, null)], null);
  expect(new Set(blocks.map(block => block.weight)).size).toBe(1);
  expect(blocks.some(block => block.isRunning)).toBe(false);
});

test("the time runs from the first start to the last end, also for calls side by side", () => {
  expect(workTime([call("read", 1_000, 9_000), call("read", 2_000, 4_000)])).toBe(8_000);
  expect(workTime([call("read", 1_000, 9_000), call("read", 2_000, null)])).toBeNull();
});
