import { expect, test } from "vitest";
import { answerButtons, findRefusal, hasClearOptions, showUnseen } from "./approvals";

const allow = { optionId: "yes", name: "Yes, proceed", kind: "allow_once" };
const allowForSession = { optionId: "session", name: "Yes, for these files", kind: "allow_always" };
const deny = { optionId: "no", name: "No", kind: "reject_once" };

test("each option is a button, with the plain yes last and the wider yes in the agent's words", () => {
  expect(answerButtons([allow, allowForSession, deny])).toEqual([
    { optionID: "no", label: "Deny", key: "N", isPrimary: false, isRefusal: true },
    { optionID: "session", label: "Yes, for these files", key: null, isPrimary: false, isRefusal: false },
    { optionID: "yes", label: "Allow", key: "Y", isPrimary: true, isRefusal: false },
  ]);
});

test("two options of one kind keep the agent's words, and one key presses only the first", () => {
  const buttons = answerButtons([allow, { optionId: "other", name: "Yes, in a copy", kind: "allow_once" }]);
  expect(buttons.map(({ label, key }) => [label, key])).toEqual([
    ["Yes, proceed", "Y"],
    ["Yes, in a copy", null],
  ]);
});

test("an option of an unknown kind gets a button and no key", () => {
  expect(answerButtons([{ optionId: "later", name: "Ask later", kind: "postpone" }])).toEqual([{ optionID: "later", label: "Ask later", key: null, isPrimary: false, isRefusal: false }]);
});

test("a character that turns the text around is written out", () => {
  expect(showUnseen("ls \u202egpj.exe\n\tnext")).toBe("ls \\u202egpj.exe\n\tnext");
});

test("a refusal that shares its ID with another option is not used", () => {
  const twin = { ...deny, optionId: allow.optionId };
  expect(hasClearOptions([allow, deny])).toBe(true);
  expect(hasClearOptions([allow, twin])).toBe(false);
  expect(hasClearOptions([])).toBe(false);
  expect(findRefusal([allow, twin])).toBeUndefined();
  expect(findRefusal([allow, twin, deny])).toBe(deny);
});
