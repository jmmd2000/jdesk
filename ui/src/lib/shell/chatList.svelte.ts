import { groupings, type Grouping } from "$lib/chats/groups";

const storageKey = "chat-grouping";

interface ChatListState {
  grouping: Grouping;
  /** The keys of the groups that are folded. */
  foldedGroups: string[];
}

export const chatList: ChatListState = $state({ grouping: groupings.find(grouping => grouping === localStorage.getItem(storageKey)) ?? "project", foldedGroups: [] });

/** This browser keeps the choice. */
export function chooseGrouping(grouping: Grouping): void {
  chatList.grouping = grouping;
  localStorage.setItem(storageKey, grouping);
}
