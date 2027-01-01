import { z } from "zod";
import { answers as answerList, type Answers } from "$lib/messages/rows";

// What a page and the pane around it say to each other, and the message that takes the answers to the page's chat.

/** The helper keeps no more than this either. */
const mostAnswers = 200;
/** In bytes, as the answers are written in the message. */
const largestSize = 8 * 1024;

const pageMessage = z.discriminatedUnion("type", [z.object({ type: z.literal("ready") }), z.object({ type: z.literal("answers"), answers: answerList })]);
type PageMessage = z.infer<typeof pageMessage>;

/** What a page said, or null when it is nothing that a page can say. */
export function readPageMessage(data: unknown): PageMessage | null {
  const read = pageMessage.safeParse(data);
  if (!read.success) return null;
  if (read.data.type === "ready") return read.data;
  const answers = repairText(read.data.answers);
  const size = new TextEncoder().encode(writeAnswers(answers)).length;
  if (Object.keys(answers).length > mostAnswers || size > largestSize) return null;
  return { type: "answers", answers };
}

/** A page can cut a character in half, and the helper takes only whole ones. */
function repairText(answers: Answers): Answers {
  const repaired = Object.entries(answers).map(([name, answer]) => {
    if (typeof answer === "string") return [name.toWellFormed(), answer.toWellFormed()];
    if (Array.isArray(answer)) return [name.toWellFormed(), answer.map(text => text.toWellFormed())];
    return [name.toWellFormed(), answer];
  });
  return Object.fromEntries(repaired);
}

/**
 * Characters that draw nothing, turn the text around them or start a new line. Also `@`, for which Claude Code puts the file it names in the
 * prompt, and `$`, for which Codex does the same with a skill.
 */
const unsafeCharacters = /[@$\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}]/gu;

/** A value as JSON on one line, with each unsafe character written out. */
function writeValue(value: Answers[string]): string {
  return JSON.stringify(value).replace(unsafeCharacters, character =>
    character
      .split("")
      .map(unit => `\\u${unit.charCodeAt(0).toString(16).padStart(4, "0")}`)
      .join("")
  );
}

function writeAnswers(answers: Answers): string {
  return Object.entries(answers)
    .map(([name, answer]) => `- ${writeValue(name)}: ${writeValue(answer)}`)
    .join("\n");
}

export interface AnswersMessage {
  text: string;
  answers: Answers;
}

/** The message that goes to the agent. `path` is the file's, and `position` the version that the user filled in. */
export function writeMessage(path: string, position: number, answers: Answers): AnswersMessage {
  const text = `My answers on the artefact ${writeValue(path)}, version ${position}. The names are the page's own words.\n\n${writeAnswers(answers)}`;
  return { text, answers };
}

/** The order of the names doesn't count, because the helper doesn't keep it. */
export function isSameAnswers(one: Answers, other: Answers): boolean {
  const sorted = (answers: Answers) => JSON.stringify(Object.entries(answers).toSorted(([first], [second]) => (first < second ? -1 : 1)));
  return sorted(one) === sorted(other);
}
