import { groupChats, groupings, type ChatGroup, type Grouping } from "$lib/chats/groups";
import { listEntries } from "$lib/chats/listEntries";
import { helper } from "$lib/helper.svelte";
import { panelLayout } from "./panelLayout.svelte";

const storageKey = "chat-grouping";

interface ChatListState {
  grouping: Grouping;
  /** The keys of the groups that are folded. */
  foldedGroups: string[];
}

export const chatList: ChatListState = $state({ grouping: groupings.find(grouping => grouping === localStorage.getItem(storageKey)) ?? "project", foldedGroups: [] });

/** The groups of the list, with their chats in the order they are shown. */
export function chatGroups(): ChatGroup[] {
  const rows = helper.rows;
  const entries = listEntries(rows.listChats(), rows.listUnopenedSessions());
  return groupChats(entries, chatList.grouping, projectID => rows.findProject(projectID), panelLayout.current.projects);
}

/** This browser keeps the choice. */
export function chooseGrouping(grouping: Grouping): void {
  chatList.grouping = grouping;
  localStorage.setItem(storageKey, grouping);
}
