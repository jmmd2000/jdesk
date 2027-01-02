import { describe, expect, test } from "vitest";
import type { QuotaMeter } from "$lib/messages/replies";
import { highestLine, listPlans, openAgents } from "./plans";

const now = new Date(2026, 4, 6, 12, 0).getTime();
const hour = 3_600_000;

function meter(columns: Partial<QuotaMeter>): QuotaMeter {
  return { agent: "claude", pool: "plan", meter: "five_hour", label: "5-hour limit", window: "PT5H", used_percent: 27, resets_at: now + hour, state: "available", seen_at: now, ...columns };
}

function lines(...quota: QuotaMeter[]) {
  return listPlans(quota, now).flatMap(plan => plan.lines);
}

describe("a plan's lines", () => {
  test("a window is named by its length, and by the vendor's label when two have the same length", () => {
    const week = { window: "P7D", label: "Weekly limit" };
    expect(lines(meter({}), meter({ ...week, meter: "week" })).map(line => line.label)).toEqual(["5 hours", "Week"]);
    expect(lines(meter({ ...week, meter: "week" }), meter({ meter: "model", window: "P7D", label: "Weekly Opus limit" })).map(line => line.label)).toEqual(["Weekly limit", "Weekly Opus limit"]);
    expect(lines(meter({ ...week, meter: "week" }), meter({ ...week, meter: "week", pool: "seven_day_opus" })).map(line => line.label)).toEqual(["Week", "Week, Opus"]);
    expect(lines(meter({ window: "P1M" }))[0].label).toBe("5-hour limit");
  });

  test("pools with limits of their own keep them together, the shortest first", () => {
    const week = { meter: "week", window: "P7D", label: "Weekly limit" };
    const first = { pool: "First models" };
    const second = { pool: "Second models" };
    const shown = lines(meter({ ...first, ...week }), meter(first), meter({ ...second, ...week }), meter(second));
    expect(shown.map(line => [line.pool, line.label])).toEqual([
      ["First models", "5 hours"],
      ["First models", "Week"],
      ["Second models", "5 hours"],
      ["Second models", "Week"],
    ]);
    expect(lines(meter({}), meter(week), meter({ ...week, pool: "seven_day_opus" })).map(line => line.pool)).toEqual([null, null, null]);
  });

  test("a window that has reset since it was reported gives no figure and no warning", () => {
    expect(lines(meter({ used_percent: 97, resets_at: now - 1 }))[0]).toMatchObject({ percent: null, isNear: false, ending: "Reset" });
  });

  test("the part of a window that has passed comes from its length and its reset", () => {
    const passed = (columns: Partial<QuotaMeter>) => lines(meter(columns))[0].passed;
    expect(passed({ resets_at: now + hour })).toBe(80);
    expect(passed({ window: "P7D", resets_at: now + 3.5 * 24 * hour })).toBe(50);
    expect(passed({ resets_at: null })).toBeNull();
    expect(passed({ window: "P1M" })).toBeNull();
  });

  test("a pool with no meter is shown only when it is used up", () => {
    const pool = { meter: "", window: null, used_percent: null, resets_at: null };
    const credits = meter({ ...pool, agent: "codex", pool: "credits", label: "Credits", state: "exhausted" });
    const extra = meter({ ...pool, pool: "extra_usage", label: "Extra usage", state: "unavailable" });
    expect(lines(credits, extra)).toMatchObject([{ label: "Credits", isUsedUp: true, isNear: true, percent: null }]);
  });

  test("the reset is a time today, a weekday within a week and a date after that", () => {
    const endings = [hour, 13 * hour, 6 * 24 * hour, 7 * 24 * hour].map(wait => lines(meter({ resets_at: now + wait }))[0].ending);
    expect(endings).toEqual(["Resets 13:00", "Resets Thu 01:00", "Resets Tue 12:00", "Resets 13 May"]);
  });
});

test("the plans of the chat's agent and of its subagents are open, and all of them without a chat", () => {
  expect(openAgents("codex", [])).toEqual(["codex"]);
  expect(openAgents("codex", ["claude", null, "codex"])).toEqual(["claude", "codex"]);
  expect(openAgents(null, [])).toEqual(["claude", "codex", "antigravity"]);
});

test("a closed plan shows its highest percentage, and a pool without one only when there is no other", () => {
  const usedUp = meter({ meter: "", window: null, used_percent: null, resets_at: null, pool: "credits", state: "exhausted" });
  const highest = (...quota: QuotaMeter[]) => highestLine(listPlans(quota, now)[0]);
  expect(highest(usedUp, meter({}), meter({ meter: "week", window: "P7D", used_percent: 64 })).percent).toBe(64);
  expect(highest(usedUp)).toMatchObject({ percent: null, ending: "Used up" });
});
