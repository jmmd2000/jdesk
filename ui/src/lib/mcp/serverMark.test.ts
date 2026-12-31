import fc from "fast-check";
import { expect, test } from "vitest";
import { markSquares, serverColour } from "./serverMark";

/** The mark as text, a line for each row. */
function draw(name: string): string[] {
  const rows = Array.from({ length: 7 }, () => Array<string>(7).fill("."));
  for (const { x, y, isFaint } of markSquares(name)) rows[y][x] = isFaint ? "+" : "#";
  return rows.map(row => row.join(""));
}

// A server that got another mark would not be recognised, so these stay as they are.
test("a name keeps its mark and its colour", () => {
  expect(draw("tides")).toMatchInlineSnapshot(`
    [
      ".......",
      ".......",
      "..#+#..",
      ".#####.",
      "...#...",
      ".##.##.",
      "...+...",
    ]
  `);
  expect(serverColour("tides")).toMatchInlineSnapshot(`"light-dark(oklch(0.6 0.15 350), oklch(0.76 0.13 350))"`);
});

test("any name has a mark that is mirrored and not empty", () => {
  const oddNames = fc.constantFrom("", " ", "\0", "\ud800", "🌊", "../..", "<svg>", "潮汐", "a".repeat(5000));
  fc.assert(
    fc.property(fc.oneof(oddNames, fc.string({ unit: "binary" })), name => {
      const rows = draw(name);
      expect(rows.join("")).toMatch(/[#+]/);
      expect(rows.map(row => [...row].reverse().join(""))).toEqual(rows);
      expect(draw(name)).toEqual(rows);
      expect(serverColour(name)).toMatch(/^light-dark\(oklch\(0\.6 0\.15 \d+\), oklch\(0\.76 0\.13 \d+\)\)$/);
    })
  );
});
