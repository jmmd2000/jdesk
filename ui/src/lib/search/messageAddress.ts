import { resolve } from "$app/paths";
import type { SearchHit } from "$lib/messages/replies";

/** A chat, at one of its messages. */
export function messageAddress(chatID: string, { message_id, position }: SearchHit): string {
  return `${resolve("/chat/[id]", { id: chatID })}?${new URLSearchParams({ message: message_id, position: String(position) })}`;
}
