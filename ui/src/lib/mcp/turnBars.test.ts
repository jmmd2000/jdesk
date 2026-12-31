import fc from "fast-check";
import { expect, test } from "vitest";
import { describeBar, turnBars } from "./turnBars";

test("up to 40 turns have a bar each, and one more turn puts them in pairs", () => {
  const calling = [
    { turn: 1, calls: 2 },
    { turn: 40, calls: 3 },
  ];
  const single = turnBars(40, calling);
  expect(single).toHaveLength(40);
  expect([single[0], single[39]].map(describeBar)).toEqual(["Turn 1: 2 calls", "Turn 40: 3 calls"]);

  const pairs = turnBars(41, [...calling, { turn: 41, calls: 1 }]);
  expect(pairs).toHaveLength(21);
  expect(pairs.slice(-2).map(describeBar)).toEqual(["Turns 39 to 40: 3 calls", "Turn 41: 1 call"]);
});

test("the bars cover every turn once, in order, and lose no call", () => {
  const chats = fc.integer({ min: 1, max: 3000 }).chain(turnCount =>
    fc.record({
      turnCount: fc.constant(turnCount),
      calling: fc.uniqueArray(fc.record({ turn: fc.integer({ min: 1, max: turnCount }), calls: fc.integer({ min: 1, max: 50 }) }), { selector: ({ turn }) => turn }),
    })
  );
  fc.assert(
    fc.property(chats, ({ turnCount, calling }) => {
      const bars = turnBars(turnCount, calling);
      expect(bars.length).toBeLessThanOrEqual(40);
      expect(bars[0].first).toBe(1);
      expect(bars.at(-1)?.last).toBe(turnCount);
      for (const [index, bar] of bars.slice(1).entries()) expect(bar.first).toBe(bars[index].last + 1);
      for (const bar of bars) {
        const inBar = calling.filter(({ turn }) => turn >= bar.first && turn <= bar.last);
        expect(bar.calls).toBe(inBar.reduce((sum, { calls }) => sum + calls, 0));
      }
    })
  );
});
