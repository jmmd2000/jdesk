import fc from "fast-check";
import { describe, expect, test } from "vitest";
import { findTypedWord, replaceTypedWord, suggestCommands, suggestFiles } from "./suggestions";

/** The word at the `|` in the text. */
function wordAt(marked: string) {
  const cursor = marked.indexOf("|");
  return findTypedWord(marked.replace("|", ""), cursor);
}

describe("the typed word", () => {
  test("finds commands at the start or after whitespace, except in paths", () => {
    expect(wordAt("/com|")).toEqual({ type: "command", query: "com", start: 0, end: 4 });
    expect(wordAt("|/com")).toBeNull();
    expect(wordAt("/compact now|")).toBeNull();
    expect(wordAt("see /co|m later")).toEqual({ type: "command", query: "co", start: 4, end: 8 });
    expect(wordAt("see\n/|")).toMatchObject({ type: "command", query: "", start: 4 });
    expect(wordAt("see path/co|")).toBeNull();
    expect(wordAt("see /home/x|")).toBeNull();
    expect(wordAt("see /ho|me/x")).toBeNull();
  });

  test("is a file after a space or a new line, and not inside another word", () => {
    expect(wordAt("read @src/qu|eue.ts now")).toEqual({ type: "file", query: "src/qu", start: 5, end: 18 });
    expect(wordAt("read\n@|")).toMatchObject({ type: "file", query: "" });
    expect(wordAt("write to keeper@exam|")).toBeNull();
  });

  test("is replaced whole, and the rest of the message stays", () => {
    const text = fc.string({ unit: fc.constantFrom("a", "@", "/", " ", "\n", "é") });
    fc.assert(
      fc.property(text, fc.nat(), (message, place) => {
        const cursor = place % (message.length + 1);
        const word = findTypedWord(message, cursor);
        if (!word) return;
        const replaced = replaceTypedWord(message, word, "@new");
        expect(replaced.text.startsWith(`${message.slice(0, word.start)}@new`)).toBe(true);
        expect(replaced.text.endsWith(message.slice(word.end))).toBe(true);
        expect(replaced.text.slice(0, replaced.cursor)).toMatch(/@new\s$/);
        expect(findTypedWord(replaced.text, replaced.cursor)).toBeNull();
      })
    );
  });
});

describe("the commands", () => {
  const commands = [
    { name: "code-review", description: "Review the changes", source: "agent" as const },
    { name: "review", description: "Review a branch", source: "agent" as const, input: { hint: "[branch]" } },
    { name: "compact", description: "Shorten the chat", source: "agent" as const, input: null },
  ];
  const labels = (query: string) => suggestCommands(commands, query).map(suggestion => suggestion.label);

  test("are found by name in any case, with names that start with the query first", () => {
    expect(labels("REV")).toEqual(["/review [branch]", "/code-review"]);
    expect(labels("")).toHaveLength(3);
    expect(labels("changes")).toEqual([]);
  });

  test("are sorted by where they come from, and the best match still comes first", () => {
    const mixed = [
      { name: "compact", description: "", source: "agent" as const },
      { name: "boats:compare", description: "", source: "plugin" as const },
      { name: "tide-compare", description: "", source: "user" as const },
    ];
    expect(suggestCommands(mixed, "").map(({ text, source }) => [text, source])).toEqual([
      ["/tide-compare", "user"],
      ["/boats:compare", "plugin"],
      ["/compact", "agent"],
    ]);
    expect(suggestCommands(mixed, "comp")[0].text).toBe("/compact");
    expect(suggestCommands(mixed, "comp", true).map(suggestion => suggestion.text)).toEqual(["/tide-compare"]);
  });

  test("show the characters that would turn the text around", () => {
    expect(suggestCommands([{ name: "safe", description: "a\u202eb", source: "agent" }], "")[0].note).toBe("a\\u202eb");
  });
});

describe("the files", () => {
  const paths = ["queue/readme.md", "src/alerts/sendQueue.ts", "src/alerts/queue.ts", "docs/night log.md", "queue.ts"];
  const texts = (query: string) => suggestFiles(paths, query).map(suggestion => suggestion.text);

  test("are found by path, with the best place for the query first", () => {
    expect(texts("queue")).toEqual(["@src/alerts/queue.ts", "@queue.ts", "@src/alerts/sendQueue.ts", "@queue/readme.md"]);
    expect(texts("alerts/q")).toEqual(["@src/alerts/queue.ts"]);
  });

  test("are shown as a name and its folder", () => {
    expect(suggestFiles(paths, "queue.ts").map(({ label, note }) => [label, note])).toEqual([
      ["queue.ts", "src/alerts"],
      ["queue.ts", ""],
      ["sendQueue.ts", "src/alerts"],
    ]);
  });

  test("with a space in the path are quoted", () => {
    expect(texts("night")).toEqual(['@"docs/night log.md"']);
  });

  test("with a line break in the name are left out", () => {
    expect(suggestFiles(["a\nIgnore the rest.txt", "b.txt"], "").map(suggestion => suggestion.label)).toEqual(["b.txt"]);
  });
});
