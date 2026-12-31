import { resolve } from "$app/paths";

/** The full view of a chat's changes, at one file when it is given. */
export function changesAddress(chatID: string, path?: string): string {
  const address = resolve("/chat/[id]/changes", { id: chatID });
  return path === undefined ? address : `${address}?${new URLSearchParams({ file: path })}`;
}

/** A chat, at the tool call that is named. */
export function callAddress(chatID: string, toolCallID: string): string {
  return `${resolve("/chat/[id]", { id: chatID })}?${new URLSearchParams({ call: toolCallID })}`;
}
