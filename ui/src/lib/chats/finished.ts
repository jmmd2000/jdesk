import type { ChatRow } from "$lib/messages/rows";

export type ChatStates = ReadonlyMap<string, ChatRow["state"]>;

export function chatStates(chats: ChatRow[]): ChatStates {
  return new Map(chats.map(chat => [chat.id, chat.state]));
}

/** The chats whose turn ended since `before`, without the open one. A chat that was not held then has just been loaded, so it doesn't count. */
export function finishedChats(before: ChatStates, now: ChatStates, openID: string | undefined): string[] {
  return [...now].filter(([id, state]) => state === "idle" && (before.get(id) ?? "idle") !== "idle" && id !== openID).map(([id]) => id);
}
