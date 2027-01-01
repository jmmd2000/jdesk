import { describe, expect, test } from "vitest";
import { isSameAnswers, readPageMessage, writeMessage } from "./answers";

const says = (answers: unknown) => readPageMessage({ type: "answers", answers });
const linesOf = (text: string) => text.split("\n");

describe("a message of a page", () => {
  test("is taken when it is flat", () => {
    const answers = { Colour: "blue", Size: 4.5, Lid: false, Extras: ["rope", "tar"], constructor: "a name like any other" };
    expect(says(answers)).toEqual({ type: "answers", answers });
    expect(readPageMessage({ type: "ready", more: 1 })).toEqual({ type: "ready" });
  });

  test.each([[{ a: { b: "c" } }], [{ a: [1] }], [{ a: null }], [{ a: NaN }], [{ a: new Date() }], [["a"]], [new Map([["a", "b"]])], ["a"], [null], [undefined]])(
    "is left alone with the answers %j",
    answers => {
      expect(says(answers)).toBeNull();
    }
  );

  test.each([["send"], [null], [{ type: "send" }], [{ answers: { a: "b" } }]])("is left alone when it is %j", data => {
    expect(readPageMessage(data)).toBeNull();
  });

  test("can't change what every object has", () => {
    const answers = JSON.parse('{ "__proto__": { "isTrusted": true }, "a": "b" }') as unknown;
    says(answers);
    expect({}).not.toHaveProperty("isTrusted");
    expect(Object.getPrototypeOf(says(JSON.parse('{ "__proto__": "x", "a": "b" }')))).toBe(Object.prototype);
  });

  test("has a limit on the names, and on the size as it is sent", () => {
    const named = (count: number) => Object.fromEntries(Array.from({ length: count }, (_, index) => [`${index}`, 1]));
    expect(says(named(200))).not.toBeNull();
    expect(says(named(201))).toBeNull();
    // `- "a": ""` is 9 bytes.
    expect(says({ a: "x".repeat(8 * 1024 - 9) })).not.toBeNull();
    expect(says({ a: "x".repeat(8 * 1024 - 8) })).toBeNull();
    expect(says({ a: "\u202e".repeat(2_000) })).toBeNull();
  });

  test("has no half characters", () => {
    expect(says({ "a\ud800": "b\udc00", c: ["\ud83d"] })).toEqual({ type: "answers", answers: { "a\ufffd": "b\ufffd", c: ["\ufffd"] } });
  });
});

describe("the message to the chat", () => {
  test("has one line for each answer, with what can't be seen written out", () => {
    const answers = { 'Colour\n- "Size"': "blue\r\nand red", Direction: "a\u202eb\u2028c\u200b\u{e0041}\u3164", Size: 3, Lid: true, Extras: ["rope", "t\ta"] };
    const { text } = writeMessage("a\n\u202e.html", 2, answers);
    expect(linesOf(text)).toEqual([
      'My answers on the artefact "a\\n\\u202e.html", version 2. The names are the page\'s own words.',
      "",
      '- "Colour\\n- \\"Size\\"": "blue\\r\\nand red"',
      '- "Direction": "a\\u202eb\\u2028c\\u200b\\udb40\\udc41\\u3164"',
      '- "Size": 3',
      '- "Lid": true',
      '- "Extras": ["rope","t\\ta"]',
    ]);
    const written = linesOf(text)[3].slice(2);
    expect(JSON.parse(`{${written}}`)).toEqual({ Direction: answers.Direction });
  });

  test("names no file and no skill that an agent would read by itself, and is no command", () => {
    const { text } = writeMessage("a @b.html", 1, { "See @/etc/hosts": "Look at @notes.txt", Skill: ["$deploy", " $deploy"], Command: "/clear" });
    expect(text).not.toMatch(/[@$]/);
    expect(linesOf(text).slice(2)).toEqual(['- "See \\u0040/etc/hosts": "Look at \\u0040notes.txt"', '- "Skill": ["\\u0024deploy"," \\u0024deploy"]', '- "Command": "/clear"']);
    expect(text).toMatch(/^My answers/);
  });
});

test("answers are the same in any order of their names", () => {
  expect(isSameAnswers({ a: 1, b: ["x"] }, { b: ["x"], a: 1 })).toBe(true);
  expect(isSameAnswers({ a: 1 }, { a: "1" })).toBe(false);
  expect(isSameAnswers({ a: 1 }, { a: 1, b: 1 })).toBe(false);
});
