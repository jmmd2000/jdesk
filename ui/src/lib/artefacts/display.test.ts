import { describe, expect, test } from "vitest";
import type { Artefact } from "$lib/data/rowStore";
import { chooseDisplay, imageLimit, markdownLimit, pickVersion, textLimit } from "./display";

describe("how an artefact is shown", () => {
  test("each kind has its own way", () => {
    expect(chooseDisplay("markdown", 10)).toBe("markdown");
    expect(chooseDisplay("text", 10)).toBe("text");
    expect(chooseDisplay("image", 10)).toBe("image");
    expect(chooseDisplay("html", 10)).toBe("page");
    expect(chooseDisplay("other", 10)).toBe("download");
  });

  test("long Markdown is shown as text, and what is too large to draw is a download", () => {
    expect(chooseDisplay("markdown", markdownLimit)).toBe("markdown");
    expect(chooseDisplay("markdown", markdownLimit + 1)).toBe("text");
    expect(chooseDisplay("markdown", textLimit + 1)).toBe("download");
    expect(chooseDisplay("text", textLimit)).toBe("text");
    expect(chooseDisplay("text", textLimit + 1)).toBe("download");
    expect(chooseDisplay("image", imageLimit + 1)).toBe("download");
  });

  test("a page of any size stays in its frame, and is never shown as text of the interface", () => {
    expect(chooseDisplay("html", imageLimit * 10)).toBe("page");
  });

  test("a file with nothing in it is empty, whatever its kind", () => {
    expect(chooseDisplay("image", 0)).toBe("empty");
    expect(chooseDisplay("html", 0)).toBe("empty");
  });
});

describe("the version shown", () => {
  const versions = [1, 2, 3].map(position => ({ id: `v${position}`, change: 1, artefact_id: "a", turn_id: null, position, content_hash: "", size: 1, seen_at: position }));
  const artefact: Artefact = { row: { id: "a", change: 1, chat_id: "chat", path: "a.md", kind: "markdown", scripts_allowed: false, answers: null, sent_answers: null, created_at: 0 }, versions };

  test("is the one the address names, and the newest when it names none that exists", () => {
    expect(pickVersion(artefact, "2").position).toBe(2);
    expect(pickVersion(artefact, null).position).toBe(3);
    expect(pickVersion(artefact, "9").position).toBe(3);
    expect(pickVersion(artefact, "two").position).toBe(3);
  });
});
