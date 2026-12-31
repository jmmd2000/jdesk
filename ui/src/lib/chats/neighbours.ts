import { isWaitingForAnswer, type ChatGroup } from "./groups";
import type { ListEntry } from "./listEntries";

/**
 * The chat before or after the open one, in the order of the list. A folded group is passed over, also when the open chat is in it. With no
 * chat open it is the first or the last one.
 */
export function neighbourEntry(groups: ChatGroup[], foldedKeys: string[], openID: string | undefined, step: 1 | -1): ListEntry | undefined {
  const places = groups.flatMap(group => group.entries.map(entry => ({ entry, isShown: !foldedKeys.includes(group.key) })));
  const open = places.findIndex(({ entry }) => entry.id === openID);
  const before = open === -1 ? places : places.slice(0, open);
  const inOrder = step === 1 ? places.slice(open + 1) : before.toReversed();
  return inOrder.find(place => place.isShown)?.entry;
}

/** The next chat that needs an answer, after the open one and then from the top. One in a folded group counts too. */
export function nextWaitingEntry(groups: ChatGroup[], openID: string | undefined): ListEntry | undefined {
  const entries = groups.flatMap(group => group.entries);
  const open = entries.findIndex(entry => entry.id === openID);
  return [...entries.slice(open + 1), ...entries.slice(0, Math.max(open, 0))].find(isWaitingForAnswer);
}
