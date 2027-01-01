import type { SlashCommand } from "$lib/messages/rows";
import { shortcutLabel } from "$lib/shortcuts";
import { showUnseen } from "./approvals";

/** The word at the cursor, when it asks for a list: a command, skill or file name. */
export interface TypedWord {
  type: "command" | "file";
  /** What was typed after the `/` or the `@`, up to the cursor. */
  query: string;
  start: number;
  end: number;
}

export interface Suggestion {
  label: string;
  note: string;
  /** Where a command comes from. Null for a file. */
  source: SlashCommand["source"] | null;
  /** What takes the place of the typed word. */
  text: string;
}

/** More than this is no help to someone who is still typing. */
const fileLimit = 50;

export function findTypedWord(text: string, cursor: number): TypedWord | null {
  const before = text.slice(0, cursor);
  const rest = text.slice(cursor).match(/^\S*/)?.[0] ?? "";
  const end = cursor + rest.length;
  const slash = shortcutLabel("commands");
  const command = before.match(new RegExp(`(?:^|\\s)${slash}([^\\s${slash}]*)$`));
  if (command && !rest.includes(slash)) return { type: "command", query: command[1], start: cursor - command[1].length - 1, end };
  const file = before.match(new RegExp(`(?:^|\\s)${shortcutLabel("files")}(\\S*)$`));
  if (file) return { type: "file", query: file[1], start: cursor - file[1].length - 1, end };
  return null;
}

/** The items that pass a test. Those that pass the first test come first, then those that pass the second, and so on. */
function rank<Item>(items: Item[], tests: ((item: Item) => boolean)[]): Item[] {
  const place = (item: Item) => tests.findIndex(test => test(item));
  return items.filter(item => place(item) !== -1).toSorted((first, second) => place(first) - place(second));
}

/** The user's own come first, and what is built into the agent last. */
const sources: SlashCommand["source"][] = ["user", "project", "skill", "plugin", "account", "agent"];

/** The commands with the query in their name. Names that start with it come first. With no query they are sorted by where they come from. */
export function suggestCommands(commands: SlashCommand[], query: string, isInMessage = false): Suggestion[] {
  const wanted = query.toLowerCase();
  const available = isInMessage ? commands.filter(command => command.source === "user") : commands;
  const sorted = available.toSorted((first, second) => sources.indexOf(first.source) - sources.indexOf(second.source));
  const found = rank(sorted, [command => command.name.toLowerCase().startsWith(wanted), command => command.name.toLowerCase().includes(wanted)]);
  return found.map(({ name, description, source, input }) => ({
    label: showUnseen(input ? `/${name} ${input.hint}` : `/${name}`),
    note: showUnseen(description),
    source,
    text: `/${name}`,
  }));
}

function fileName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** A path with a space in it is quoted, so its end is clear. */
function mention(path: string): string {
  return /\s/.test(path) ? `@"${path}"` : `@${path}`;
}

/** The files with the query in their path. Names that start with it come first, then names that hold it. */
export function suggestFiles(paths: string[], query: string): Suggestion[] {
  const wanted = query.toLowerCase();
  // A line break in a name could pass for the next line of the message.
  const usable = paths.filter(path => !/\p{Cc}/u.test(path));
  const found = rank(usable, [path => fileName(path).toLowerCase().startsWith(wanted), path => fileName(path).toLowerCase().includes(wanted), path => path.toLowerCase().includes(wanted)]);
  return found.slice(0, fileLimit).map(path => {
    const name = fileName(path);
    return { label: showUnseen(name), note: showUnseen(path.slice(0, -name.length - 1)), source: null, text: mention(path) };
  });
}

/** Puts a suggestion in place of the typed word, with a space after it, and returns where the cursor goes. */
export function replaceTypedWord(text: string, word: TypedWord, replacement: string): { text: string; cursor: number } {
  const after = text.slice(word.end);
  const start = `${text.slice(0, word.start)}${replacement}`;
  const isSpaced = /^\s/.test(after);
  return { text: isSpaced ? start + after : `${start} ${after}`, cursor: start.length + 1 };
}
