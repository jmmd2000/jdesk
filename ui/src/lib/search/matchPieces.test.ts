import { expect, test } from "vitest";
import { matchPieces } from "./matchPieces";

test("marks each match in any case, and takes no sign for a pattern", () => {
  const marked = (name: string, wanted: string) =>
    matchPieces(name, wanted)
      .map(piece => (piece.is_match ? `[${piece.text}]` : piece.text))
      .join("");
  expect(marked("Tide table, tide data", "tide")).toBe("[Tide] table, [tide] data");
  expect(marked("notes.md (old)", ".md (")).toBe("notes[.md (]old)");
  expect(marked("notes", ".")).toBe("notes");
  expect(marked("notes", "")).toBe("notes");
});
