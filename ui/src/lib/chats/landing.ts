import type { MessageRow } from "$lib/messages/rows";
import type { ThreadItem } from "./thread";

export interface Landing {
  /** The thing in the thread to scroll to. */
  itemKey?: string;
  /** The lane to open and scroll to, for a message that a subagent wrote. */
  laneID?: string;
}

/**
 * Where a message is in the thread. A message that has nothing of its own there, such as one in a turn that writes a summary, is found at the
 * nearest message before it. Null while the message is not loaded.
 */
export function findLanding(items: ThreadItem[], messages: MessageRow[], messageID: string): Landing | null {
  const index = messages.findIndex(message => message.id === messageID);
  if (index === -1) return null;
  const { subagent_id: laneID } = messages[index];
  if (laneID !== null) return { laneID };
  const itemKeys = new Set(items.map(item => item.key));
  const nearest = messages.slice(0, index + 1).findLast(message => itemKeys.has(message.id));
  return { itemKey: nearest?.id ?? items[0]?.key };
}
