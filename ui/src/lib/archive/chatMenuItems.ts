import type { MenuItem } from "$lib/components/Menu.svelte";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";
import { chatCopies } from "$lib/outside/chatCopies.svelte";
import { chatFiling } from "./chatFiling.svelte";

/** What can be done with a session from outside that is not a chat yet. */
export function sessionMenuItems(sessionID: string): MenuItem[] {
  if (!helper.offers("archive")) return [];
  return [{ type: "action", label: "Archive", icon: "archive", isDisabled: false, run: () => void chatFiling.archiveSession(sessionID) }];
}

/** What can be done with a whole chat. One that works or waits for an answer has to end its turn before it is archived or deleted. */
export function chatMenuItems(chat: ChatRow): MenuItem[] {
  const isBusy = chat.state !== "idle";
  const isArchived = chat.archived_at !== null;
  const items: MenuItem[] = [];
  if (helper.offers("rename")) items.push({ type: "action", label: "Rename", icon: "pen", isDisabled: false, run: () => chatFiling.askForTitle(chat) });
  items.push({ type: "action", label: "Copy folder path", icon: "folder", isDisabled: false, run: () => void navigator.clipboard.writeText(chat.folder) });
  if (chat.is_shared && !isArchived && helper.offers("outside")) {
    items.push({ type: "action", label: "Continue in a copy", icon: "branch", isDisabled: isBusy, run: () => void chatCopies.make(chat) });
  }
  if (helper.offers("archive")) {
    items.push(
      { type: "line" },
      { type: "action", label: isArchived ? "Restore" : "Archive", icon: isArchived ? "restore" : "archive", isDisabled: isBusy, run: () => void chatFiling.setArchived(chat.id, !isArchived) },
      { type: "action", label: "Delete", icon: "trash", isDisabled: isBusy, run: () => chatFiling.askToDelete(chat) }
    );
  }
  return items;
}
