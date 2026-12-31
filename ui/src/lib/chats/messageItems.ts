import type { Attachment, MessageRow } from "$lib/messages/rows";

/** A message as it is drawn. `key` stays the same while the message grows. */
export type MessageItem =
  | { type: "prompt"; key: string; text: string; attachments: Attachment[] }
  /** Text that was sent in front of the first message of a segment. */
  | { type: "handover"; key: string; text: string }
  | { type: "reply"; key: string; text: string; thoughts: string[] }
  /** Thinking with no reply after it yet. */
  | { type: "thoughts"; key: string; thoughts: string[] };

/** Prompts and replies in order, with each run of thoughts under the reply that follows it. */
export function messageItems(messages: MessageRow[]): MessageItem[] {
  const items: MessageItem[] = [];
  let thoughts: MessageRow[] = [];
  for (const message of messages) {
    switch (message.role) {
      case "thought":
        thoughts.push(message);
        break;
      case "user":
        items.push({ type: "prompt", key: message.id, text: message.text, attachments: message.attachments });
        break;
      case "handover":
        items.push({ type: "handover", key: message.id, text: message.text });
        break;
      case "agent":
        items.push({ type: "reply", key: message.id, text: message.text, thoughts: thoughts.map(thought => thought.text) });
        thoughts = [];
        break;
    }
  }
  if (thoughts.length > 0) items.push({ type: "thoughts", key: thoughts[0].id, thoughts: thoughts.map(thought => thought.text) });
  return items;
}
