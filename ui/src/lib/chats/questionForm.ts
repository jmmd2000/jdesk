import { z } from "zod";

// A question's form, read from the JSON schema the agent sent. ACP allows a flat object with these kinds of property.

const option = z.object({ const: z.string(), title: z.string(), description: z.string().nullish() });
const described = z.object({ title: z.string().nullish(), description: z.string().nullish() });

const textProperty = described.extend({
  type: z.literal("string"),
  oneOf: z.array(option).nullish(),
  enum: z.array(z.string()).nullish(),
  default: z.string().nullish(),
  minLength: z.number().nullish(),
  maxLength: z.number().nullish(),
  pattern: z.string().nullish(),
  format: z.string().nullish(),
});
const numberProperty = described.extend({
  type: z.enum(["number", "integer"]),
  default: z.number().nullish(),
  minimum: z.number().nullish(),
  maximum: z.number().nullish(),
});
const booleanProperty = described.extend({ type: z.literal("boolean"), default: z.boolean().nullish() });
const listProperty = described.extend({
  type: z.literal("array"),
  items: z.union([z.object({ anyOf: z.array(option) }), z.object({ enum: z.array(z.string()) })]),
  default: z.array(z.string()).nullish(),
  minItems: z.number().nullish(),
  maxItems: z.number().nullish(),
});

const formSchema = z.object({
  type: z.literal("object"),
  properties: z.record(z.string(), z.discriminatedUnion("type", [textProperty, numberProperty, booleanProperty, listProperty])),
  required: z.array(z.string()).nullish(),
});

interface FormOption {
  value: string;
  label: string;
  description: string | null;
}

interface FieldBase {
  key: string;
  label: string;
  description: string | null;
  isRequired: boolean;
}

export type FormField = FieldBase &
  (
    | { type: "choice"; options: FormOption[]; initial: string }
    | { type: "choices"; options: FormOption[]; initial: string[]; fewest: number; most: number }
    | { type: "text"; initial: string; shortest: number; longest: number; pattern: string | null; format: string | null }
    | { type: "number"; initial: string; isWhole: boolean; smallest: number; largest: number }
    | { type: "yesOrNo"; initial: boolean }
  );

/** What a field holds: the text of a box or the chosen option, the ticked options, or a tick. */
export type FieldValue = string | string[] | boolean;

function fromTitled(options: z.infer<typeof option>[]): FormOption[] {
  return options.map(({ const: value, title, description }) => ({ value, label: title, description: description ?? null }));
}

function fromPlain(values: string[]): FormOption[] {
  return values.map(value => ({ value, label: value, description: null }));
}

function textField(base: FieldBase, property: z.infer<typeof textProperty>): FormField {
  const initial = property.default ?? "";
  if (property.oneOf) return { ...base, type: "choice", options: fromTitled(property.oneOf), initial };
  if (property.enum) return { ...base, type: "choice", options: fromPlain(property.enum), initial };
  const { minLength, maxLength, pattern, format } = property;
  return { ...base, type: "text", initial, shortest: minLength ?? 0, longest: maxLength ?? Infinity, pattern: pattern ?? null, format: format ?? null };
}

function numberField(base: FieldBase, property: z.infer<typeof numberProperty>): FormField {
  const { minimum, maximum } = property;
  return { ...base, type: "number", initial: property.default?.toString() ?? "", isWhole: property.type === "integer", smallest: minimum ?? -Infinity, largest: maximum ?? Infinity };
}

function listField(base: FieldBase, property: z.infer<typeof listProperty>): FormField {
  const options = "anyOf" in property.items ? fromTitled(property.items.anyOf) : fromPlain(property.items.enum);
  return { ...base, type: "choices", options, initial: property.default ?? [], fewest: property.minItems ?? 0, most: property.maxItems ?? Infinity };
}

/** Two choices with one value can't be told apart once one is sent. */
function hasRepeatedChoice(field: FormField): boolean {
  return "options" in field && new Set(field.options.map(choice => choice.value)).size < field.options.length;
}

/** The form to draw, or null when the schema asks for something it can't hold or repeats a choice. */
export function readForm(schema: unknown): FormField[] | null {
  const form = formSchema.safeParse(schema);
  if (!form.success) return null;
  const required = new Set(form.data.required ?? []);
  const fields = Object.entries(form.data.properties).map(([key, property]): FormField => {
    const base = { key, label: property.title ?? key, description: property.description ?? null, isRequired: required.has(key) };
    switch (property.type) {
      case "string":
        return textField(base, property);
      case "number":
      case "integer":
        return numberField(base, property);
      case "boolean":
        return { ...base, type: "yesOrNo", initial: property.default ?? false };
      case "array":
        return listField(base, property);
    }
  });
  return fields.some(hasRepeatedChoice) ? null : fields;
}

const formats: Record<string, { schema: z.ZodType; problem: string }> = {
  email: { schema: z.email(), problem: "Not an email address" },
  uri: { schema: z.url(), problem: "Not a web address" },
  date: { schema: z.iso.date(), problem: "Not a date" },
  "date-time": { schema: z.iso.datetime({ offset: true }), problem: "Not a date and time" },
};

function matchesPattern(text: string, pattern: string): boolean {
  try {
    return new RegExp(pattern, "u").test(text);
  } catch {
    // The agent sent a pattern the browser can't read, so there is nothing to check against.
    return true;
  }
}

function textProblem(text: string, field: Extract<FormField, { type: "text" }>): string | null {
  // JSON Schema counts characters, and a JavaScript string counts some of them twice.
  const length = [...text].length;
  if (length < field.shortest) return `At least ${field.shortest} characters`;
  if (length > field.longest) return `At most ${field.longest} characters`;
  if (field.pattern !== null && !matchesPattern(text, field.pattern)) return "Not in the right form";
  const format = formats[field.format ?? ""];
  return format && !format.schema.safeParse(text).success ? format.problem : null;
}

function numberProblem(text: string, field: Extract<FormField, { type: "number" }>): string | null {
  const number = Number(text);
  if (!Number.isFinite(number)) return "Not a number";
  if (field.isWhole && !Number.isInteger(number)) return "Not a whole number";
  if (number < field.smallest) return `At least ${field.smallest}`;
  if (number > field.largest) return `At most ${field.largest}`;
  return null;
}

function listProblem(values: string[], field: Extract<FormField, { type: "choices" }>): string | null {
  if (values.length < field.fewest) return `At least ${field.fewest}`;
  if (values.length > field.most) return `At most ${field.most}`;
  return null;
}

function isEmpty(value: FieldValue): boolean {
  return typeof value === "string" ? value.trim() === "" : Array.isArray(value) && value.length === 0;
}

function fieldProblem(field: FormField, value: FieldValue): string | null {
  if (isEmpty(value)) return field.isRequired ? "Needs an answer" : null;
  if (field.type === "text" && typeof value === "string") return textProblem(value.trim(), field);
  if (field.type === "number" && typeof value === "string") return numberProblem(value.trim(), field);
  if (field.type === "choices" && Array.isArray(value)) return listProblem(value, field);
  if (field.type === "choice") return field.options.some(candidate => candidate.value === value) ? null : "Not one of the choices";
  return null;
}

function sentValue(field: FormField, value: FieldValue): unknown {
  if (field.type === "number") return Number(value);
  return typeof value === "string" && field.type === "text" ? value.trim() : value;
}

export type CheckedAnswer = { isValid: true; content: Record<string, unknown> } | { isValid: false; problems: (string | null)[] };

/**
 * Checks what was filled in against the form. `values` and `problems` are in the order of the fields. A field left empty is
 * not sent, and a form with nothing filled in is not an answer.
 */
export function checkAnswer(fields: FormField[], values: FieldValue[]): CheckedAnswer {
  const problems = fields.map((field, index) => fieldProblem(field, values[index]));
  const filled = fields.flatMap((field, index) => (isEmpty(values[index]) ? [] : [[field.key, sentValue(field, values[index])]]));
  if (filled.length === 0 && problems.every(problem => problem === null)) return { isValid: false, problems: fields.map((_, index) => (index === 0 ? "Needs an answer" : null)) };
  if (problems.some(problem => problem !== null)) return { isValid: false, problems };
  return { isValid: true, content: Object.fromEntries(filled) };
}
