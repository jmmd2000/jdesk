import { expect, test } from "vitest";
import { isTooLong, shownLines } from "./promptFold";

test("a message is cut only when more than a few lines would be hidden", () => {
  expect([1, shownLines, shownLines + 3].map(isTooLong)).toEqual([false, false, false]);
  expect(isTooLong(shownLines + 4)).toBe(true);
});
