import type { ChatRows } from "$lib/data/rowStore";
import type { ChatRow } from "$lib/messages/rows";

/** What the user wrote last in a chat, also when it still waits to be sent. Null when nothing that is loaded has text. */
export function lastMessage(chat: ChatRow, { messages, turns }: ChatRows): string | null {
  const waiting = chat.queue.findLast(prompt => prompt.text !== "");
  if (waiting) return waiting.text;
  // In a turn of another kind, the message is an answer to a question, or a text that jdesk wrote.
  const isOwn = (turnID: string) => (turns.get(turnID)?.kind ?? "prompt") === "prompt";
  const message = messages.findLast(({ role, subagent_id, text, turn_id }) => role === "user" && subagent_id === null && text !== "" && isOwn(turn_id));
  return message?.text ?? null;
}

interface MessageBox {
  text: string;
  hasFiles: boolean;
  isCursorAtEnd: boolean;
  /** The message that was put in the box, whether it was changed since or not. */
  recalled: string | null;
}

/** The text of the box after the up arrow, which brings the last message back. Null when the key only moves the cursor. */
export function recallMessage({ text, hasFiles }: MessageBox, last: string | null): string | null {
  return text === "" && !hasFiles ? last : null;
}

/** Whether the down arrow empties the box: only while it holds the message as it came back, with the cursor where that left it. */
export function canDropRecalled({ text, hasFiles, isCursorAtEnd, recalled }: MessageBox): boolean {
  return text !== "" && text === recalled && !hasFiles && isCursorAtEnd;
}
