import type { Attachment, MessageRow } from "$lib/messages/rows";

/** A message as it is drawn. `key` stays the same while the message grows. */
export type MessageItem =
  /** `isInTurn` is set when it went into a turn that ran already. */
  | { type: "prompt"; key: string; text: string; attachments: Attachment[]; isInTurn?: true }
  /** Text that was sent in front of the first message of a segment. */
  | { type: "handover"; key: string; text: string }
  | { type: "reply"; key: string; text: string; isFinished: boolean }
  /** Thoughts with nothing between them. */
  | { type: "thoughts"; key: string; thoughts: string[] };

/** Messages in order, with each run of thoughts as one item. */
export function messageItems(messages: MessageRow[]): MessageItem[] {
  const items: MessageItem[] = [];
  for (const message of messages) {
    const last = items.at(-1);
    switch (message.role) {
      case "thought":
        if (last?.type === "thoughts") last.thoughts.push(message.text);
        else items.push({ type: "thoughts", key: message.id, thoughts: [message.text] });
        break;
      case "user":
        items.push({ type: "prompt", key: message.id, text: message.text, attachments: message.attachments });
        break;
      case "handover":
        items.push({ type: "handover", key: message.id, text: message.text });
        break;
      case "agent":
        items.push({ type: "reply", key: message.id, text: message.text, isFinished: message.final });
        break;
    }
  }
  return items;
}
