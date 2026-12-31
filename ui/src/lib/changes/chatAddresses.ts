import { resolve } from "$app/paths";
import type { ListEntry } from "$lib/chats/listEntries";

/** The full view of a chat's changes, at one file when it is given. */
export function changesAddress(chatID: string, path?: string): string {
  const address = resolve("/chat/[id]/changes", { id: chatID });
  return path === undefined ? address : `${address}?${new URLSearchParams({ file: path })}`;
}

/** A chat, at the tool call that is named. */
export function callAddress(chatID: string, toolCallID: string): string {
  return `${resolve("/chat/[id]", { id: chatID })}?${new URLSearchParams({ call: toolCallID })}`;
}

/** What a line of the chat list opens. */
export function entryAddress({ id, mark }: Pick<ListEntry, "id" | "mark">): string {
  return mark === "unopened" ? resolve("/outside/[id]", { id }) : resolve("/chat/[id]", { id });
}
