import type { ChatRows } from "$lib/data/rowStore";
import type { ChatRow, QueuedPrompt, TurnRow } from "$lib/messages/rows";
import { findRunningTurn, newestTurn, ownTurns } from "./turns";

export interface WaitingMessages {
  /** They stay until they are sent by hand. */
  isHeld: boolean;
  label: string;
  prompts: QueuedPrompt[];
}

function heldLabel(chat: ChatRow, turn: TurnRow | undefined): string {
  if (chat.last_error !== null) return "Held because the agent didn't start";
  if (chat.queue_held_reason === "no_place") return "Held until another chat is done";
  if (turn?.status === "failed") return "Held because the turn failed";
  if (turn?.status === "cancelled") return "Held because the turn was cancelled";
  if (turn?.status === "cut_short") return "Held because the turn was cut short";
  return "Held";
}

/** The waiting messages stay because another program has the chat open. */
export function isOpenElsewhere(chat: ChatRow): boolean {
  return chat.queue_held && chat.queue_held_reason === "open_elsewhere";
}

/** The message that an agent is started for. It is sent as soon as the agent is there, so it is drawn as sent. */
export function startingPrompt(chat: ChatRow, rows: ChatRows): QueuedPrompt | null {
  const isStarting = chat.state === "working" && !chat.queue_held && findRunningTurn(rows) === undefined;
  return isStarting ? (chat.queue[0] ?? null) : null;
}

/** The messages that wait to be sent, in order, and what they wait for. Null when there are none. */
export function waitingMessages(chat: ChatRow, rows: ChatRows): WaitingMessages | null {
  const starting = startingPrompt(chat, rows);
  const prompts = chat.queue.filter(prompt => prompt !== starting);
  if (prompts.length === 0) return null;
  // The notice over the message box says why, and has the ways on.
  if (!chat.queue_held || isOpenElsewhere(chat)) return { isHeld: false, label: "Waiting to send", prompts };
  return { isHeld: true, label: heldLabel(chat, newestTurn(ownTurns(rows))), prompts };
}
