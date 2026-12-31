import type { ApprovalOption, ApprovalRow, ChatRow } from "$lib/messages/rows";
import { shortcutLabel } from "$lib/shortcuts";
import { chatTitle } from "./labels";

export interface AnswerButton {
  optionID: string;
  label: string;
  /** The key that presses it. */
  key: string | null;
  isPrimary: boolean;
  /** Nothing runs because of it. An option of an unknown kind may allow something. */
  isRefusal: boolean;
}

const buttonOrder = ["reject_always", "reject_once", "allow_always", "allow_once"];

/**
 * The buttons for an approval's options, with the plain yes last. A plain yes or no gets a short name when it is the only one.
 * Every other option keeps the agent's words, because they say how far it reaches.
 */
export function answerButtons(options: ApprovalOption[]): AnswerButton[] {
  const isOnly = (option: ApprovalOption) => options.filter(other => other.kind === option.kind).length === 1;
  const isFirst = (option: ApprovalOption) => options.find(other => other.kind === option.kind) === option;
  const buttons = options.map((option): AnswerButton => {
    const button = { optionID: option.optionId, label: option.name, key: null, isPrimary: false, isRefusal: outcomes[option.kind]?.isDenied ?? false };
    if (option.kind === "allow_once") return { ...button, label: isOnly(option) ? "Allow" : option.name, key: isFirst(option) ? shortcutLabel("allow") : null, isPrimary: isFirst(option) };
    if (option.kind === "reject_once") return { ...button, label: isOnly(option) ? "Deny" : option.name, key: isFirst(option) ? shortcutLabel("deny") : null };
    return button;
  });
  const place = (button: AnswerButton) => buttonOrder.indexOf(options[buttons.indexOf(button)].kind);
  return buttons.toSorted((first, second) => place(first) - place(second));
}

/** Whether each option can be told from the others. An answer names an option by its ID, so with a repeated one a no could count as a yes. */
export function hasClearOptions(options: ApprovalOption[]): boolean {
  return options.length > 0 && new Set(options.map(option => option.optionId)).size === options.length;
}

/** The option that says no and can't be taken for another one. */
export function findRefusal(options: ApprovalOption[]): ApprovalOption | undefined {
  const clear = options.filter(option => options.filter(other => other.optionId === option.optionId).length === 1);
  return clear.find(option => option.kind === "reject_once") ?? clear.find(option => option.kind === "reject_always");
}

interface Outcome {
  label: string;
  isDenied: boolean;
}

const outcomes: Record<string, Outcome> = {
  allow_once: { label: "Allowed", isDenied: false },
  allow_always: { label: "Always allowed", isDenied: false },
  reject_once: { label: "Denied", isDenied: true },
  reject_always: { label: "Denied", isDenied: true },
};

/** How an approval ended, in a word or two. */
export function approvalOutcome({ options, answer }: ApprovalRow): Outcome {
  const chosen = options.find(option => option.optionId === answer);
  return outcomes[chosen?.kind ?? ""] ?? { label: chosen?.name ?? "Cancelled", isDenied: false };
}

const wishes: Record<string, string> = {
  read: "read a file",
  edit: "edit a file",
  delete: "delete a file",
  move: "move a file",
  search: "search",
  execute: "run a command",
  fetch: "fetch a page",
};

/** The subagent that asks something, or null when the chat's own agent does. `child` is the chat it comes from, when that is not the one it shows in. */
export function askingSubagent(request: { subagent_title: string | null }, agentName: string, child?: ChatRow): string | null {
  if (request.subagent_title) return `${agentName}'s subagent “${showUnseen(request.subagent_title)}”`;
  return child ? `“${showUnseen(chatTitle(child))}” in ${agentName}` : null;
}

/** Such as "Codex wants to run a command". */
export function approvalSentence(approval: ApprovalRow, agentName: string, child?: ChatRow): string {
  const asker = askingSubagent(approval, agentName, child) ?? agentName;
  return `${asker} wants to ${wishes[approval.kind] ?? "use a tool"}`;
}

/** Characters that draw nothing or turn the text around them, so a command could look like another one. A new line and a tab are safe. */
const unseenCharacters = /(?![\n\t])[\p{Cc}\p{Cf}]/gu;

/** The text with each unseen character written out, such as `\u202e`. */
export function showUnseen(text: string): string {
  return text.replace(unseenCharacters, character => `\\u${(character.codePointAt(0) ?? 0).toString(16).padStart(4, "0")}`);
}
