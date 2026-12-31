import type { Grouping } from "$lib/chats/groups";

interface ChatListState {
  grouping: Grouping;
  /** The keys of the groups that are folded. */
  foldedGroups: string[];
}

export const chatList: ChatListState = $state({ grouping: "project", foldedGroups: [] });
