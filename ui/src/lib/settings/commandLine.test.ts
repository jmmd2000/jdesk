import fc from "fast-check";
import { expect, test } from "vitest";
import { joinCommand, splitCommand } from "./commandLine";

test("a command that was joined splits into the same parts", () => {
  fc.assert(
    fc.property(fc.array(fc.string({ unit: fc.constantFrom("a", "-", " ", "'", '"', "\\", "é") })), parts => {
      expect(splitCommand(joinCommand(parts))).toEqual(parts);
    })
  );
});

test("a part in quotes stays whole, and a quote that is not closed is a mistake", () => {
  expect(splitCommand(`npx -y  tide-tables --station="North pier" ''`)).toEqual(["npx", "-y", "tide-tables", "--station=North pier", ""]);
  expect(splitCommand(`npx "North pier`)).toBeNull();
  expect(splitCommand("  ")).toEqual([]);
});
