import { describe, expect, test } from "vitest";
import { checkAnswer, readForm, type FieldValue } from "./questionForm";

function form(properties: Record<string, object>, required?: string[]) {
  const fields = readForm({ type: "object", properties, required });
  if (!fields) throw new Error("The form could not be read");
  return fields;
}

/** The check of a form with one field. */
function check(property: object, value: FieldValue) {
  return checkAnswer(form({ field: property }), [value]);
}

const calendar = { type: "string", title: "Calendar", oneOf: [{ const: "north", title: "North wall", description: "A week later." }] };
const other = { type: "string", title: "Other" };

describe("a form", () => {
  test("is read from a question with choices and a box for another answer", () => {
    expect(form({ question_0: calendar, question_0_custom: other })).toMatchObject([
      { key: "question_0", type: "choice", label: "Calendar", options: [{ value: "north", label: "North wall", description: "A week later." }] },
      { key: "question_0_custom", type: "text", label: "Other" },
    ]);
  });

  test("starts with the defaults", () => {
    const fields = form({
      choice: { type: "string", enum: ["a", "b"], default: "b" },
      list: { type: "array", items: { type: "string", enum: ["a", "b"] }, default: ["a"] },
      number: { type: "integer", default: 0 },
      tick: { type: "boolean", default: true },
    });
    expect(fields.map(field => field.initial)).toEqual(["b", ["a"], "0", true]);
  });

  test.each([{ type: "object", properties: { field: { type: "object" } } }, { type: "object", properties: { field: { type: "string", enum: ["a", "a"] } } }, { type: "string" }, null])(
    "that can't be drawn is refused: %j",
    schema => {
      expect(readForm(schema)).toBeNull();
    }
  );
});

describe("an answer", () => {
  test("holds only the fields that were filled in", () => {
    const fields = form({ question_0: calendar, question_0_custom: other });
    expect(checkAnswer(fields, ["", " The one in the shed "])).toEqual({ isValid: true, content: { question_0_custom: "The one in the shed" } });
    expect(checkAnswer(fields, ["north", ""])).toEqual({ isValid: true, content: { question_0: "north" } });
  });

  test("with nothing filled in is not sent", () => {
    expect(checkAnswer(form({ question_0: calendar, question_0_custom: other }), ["", " "])).toMatchObject({ isValid: false });
  });

  test("names each required field that was left empty", () => {
    expect(checkAnswer(form({ question_0: calendar, question_0_custom: other }, ["question_0"]), ["", "The shed"])).toEqual({ isValid: false, problems: ["Needs an answer", null] });
  });

  test("sends a number as a number, and a tick that is off as false", () => {
    expect(check({ type: "number" }, "2.5")).toEqual({ isValid: true, content: { field: 2.5 } });
    expect(check({ type: "boolean" }, false)).toEqual({ isValid: true, content: { field: false } });
  });

  test.each([
    ["a choice that is not offered", calendar, "east"],
    ["text that is too short", { type: "string", minLength: 3 }, "ab"],
    ["text that is too long", { type: "string", maxLength: 1 }, "ab"],
    ["text of the wrong form", { type: "string", pattern: "^[0-9]+$" }, "ab"],
    ["an email address with no domain", { type: "string", format: "email" }, "keeper"],
    ["a day that doesn't exist", { type: "string", format: "date" }, "2027-02-30"],
    ["text for a number", { type: "number" }, "two"],
    ["part of a whole number", { type: "integer" }, "1.5"],
    ["a number that is too large", { type: "number", maximum: 4 }, "5"],
    ["too few choices", { type: "array", items: { enum: ["a", "b"] }, minItems: 2 }, ["a"]],
    ["too many choices", { type: "array", items: { enum: ["a", "b"] }, maxItems: 1 }, ["a", "b"]],
  ])("is refused with %s", (_, property, value) => {
    expect(check(property, value)).toMatchObject({ isValid: false });
  });

  test("counts a character outside the basic plane as one", () => {
    expect(check({ type: "string", maxLength: 1 }, "🐟")).toMatchObject({ isValid: true });
  });

  test("with a pattern the browser can't read is sent", () => {
    expect(check({ type: "string", pattern: "(" }, "ab")).toMatchObject({ isValid: true });
  });
});
