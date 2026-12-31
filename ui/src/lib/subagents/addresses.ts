import { resolve } from "$app/paths";

/** A chat, with the lane of one of its subagents open. */
export function laneAddress(chatID: string, subagentID: string): string {
  return `${resolve("/chat/[id]", { id: chatID })}?${new URLSearchParams({ subagent: subagentID })}`;
}

/** The answers of the children that share a prompt with the one that is named, side by side. */
export function answersAddress(chatID: string, childID: string): string {
  return `${resolve("/chat/[id]/answers", { id: chatID })}?${new URLSearchParams({ child: childID })}`;
}
