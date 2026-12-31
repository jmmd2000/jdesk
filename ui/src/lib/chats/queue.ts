import type { ChatRows } from "$lib/data/rowStore";
import type { ChatRow, QueuedPrompt, TurnRow } from "$lib/messages/rows";
import { newestTurn, ownTurns } from "./turns";

export interface WaitingMessages {
  /** They stay until they are sent by hand. */
  isHeld: boolean;
  label: string;
  prompts: QueuedPrompt[];
}

function heldLabel(chat: ChatRow, turn: TurnRow | undefined): string {
  if (chat.last_error !== null) return "Held because the agent didn't start";
  if (turn?.status === "failed") return "Held because the turn failed";
  if (turn?.status === "cancelled") return "Held because the turn was cancelled";
  if (turn?.status === "cut_short") return "Held because the turn was cut short";
  return "Held";
}

/** The messages that wait to be sent, in order, and what they wait for. Null when there are none. */
export function waitingMessages(chat: ChatRow, rows: ChatRows): WaitingMessages | null {
  if (chat.queue.length === 0) return null;
  if (!chat.queue_held) return { isHeld: false, label: "Waiting to send", prompts: chat.queue };
  return { isHeld: true, label: heldLabel(chat, newestTurn(ownTurns(rows))), prompts: chat.queue };
}
