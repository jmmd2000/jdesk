import type { OpenRequest } from "$lib/data/rowStore";
import type { ChatRow } from "$lib/messages/rows";
import { isWaitingForAnswer } from "./groups";
import { listedChats } from "./listEntries";

/** The chats that need an answer, newest first. An archived chat doesn't count. */
export function waitingChats(chats: ChatRow[]): ChatRow[] {
  return listedChats(chats).filter(isWaitingForAnswer);
}

/**
 * The page's title, with the number of waiting chats in front, as in "(2) Desk · jdesk". The Windows window reads the number for its taskbar
 * icon, so a chat's own title that starts with one gets a mark in front that has no width.
 */
export function pageTitle(title: string, waitingCount: number): string {
  const name = `${title} · jdesk`;
  if (waitingCount > 0) return `(${waitingCount}) ${name}`;
  return name.startsWith("(") ? `\u2060${name}` : name;
}

/** What a chat is doing, for its row on the Desk: a state in bold, where there is one, and a line of detail. */
export function describeActivity(chat: ChatRow, request: OpenRequest | undefined): { state: string | null; detail: string } {
  if (request?.type === "approval") return { state: "Needs you.", detail: request.row.command ?? request.row.title };
  if (request?.type === "question") return { state: "Needs you.", detail: request.row.message };
  if (chat.state === "stopping") return { state: "Stopping.", detail: "" };
  if (chat.state === "starting") return { state: "Starting.", detail: "" };
  if (chat.state === "working") return { state: "Working.", detail: chat.activity ?? "" };
  if (chat.queue_held) return { state: "Held.", detail: chat.queue[0]?.text ?? "" };
  return { state: null, detail: chat.activity ?? "" };
}
