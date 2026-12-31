import { expect, test } from "vitest";
import { parseDiff } from "./diff";

/** Each line as its sign, its number and its text. */
function outline(diff: string): string[] {
  const signs = { added: "+", removed: "-", same: " ", gap: "~" };
  return parseDiff(diff).map(line => `${signs[line.type]}${line.number ?? ""} ${line.text}`);
}

test("lines are numbered from the header, removed ones as before the change and the others as after it", () => {
  const diff = ["--- a/lamp.ts", "+++ b/lamp.ts", "@@ -10,3 +12,4 @@ function light() {", " one", "-two", "+two and a half", "+three", " four", ""].join("\n");
  expect(outline(diff)).toEqual([" 12 one", "-11 two", "+13 two and a half", "+14 three", " 15 four"]);
});

test("a changed line that looks like a header is still a line", () => {
  const diff = ["@@ -1,2 +1,2 @@", "--- old note", "+++ new note", " @@ -1 +1 @@", "--- a/next.sql", "+++ b/next.sql"].join("\n");
  expect(outline(diff)).toEqual(["-1 -- old note", "+1 ++ new note", " 2 @@ -1 +1 @@"]);
});

test("two parts have a gap between them, and a header with no count is for one line", () => {
  expect(outline("@@ -1 +1 @@\n-a\n+b\n@@ -9,0 +10,2 @@\n+c\n+d\n")).toEqual(["-1 a", "+1 b", "~ ", "+10 c", "+11 d"]);
});

test("a missing last line break, Windows line ends and an empty line with no space are read", () => {
  const diff = "@@ -1,3 +1,3 @@\r\n a\r\n\r\n-b\r\n\\ No newline at end of file\r\n+c\r\n\\ No newline at end of file\r\n";
  expect(outline(diff)).toEqual([" 1 a", " 2 ", "-3 b", "+3 c"]);
});

test("a text with no parts has no lines", () => {
  expect(parseDiff("Binary files a/lamp.png and b/lamp.png differ\n")).toEqual([]);
});
