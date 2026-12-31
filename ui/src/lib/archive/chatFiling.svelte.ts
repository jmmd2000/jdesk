import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";

/** Renaming, archiving, bringing back and deleting chats, from wherever a chat is shown. */
class ChatFiling {
  /** The chat that is deleted after a yes. */
  asked = $state.raw<ChatRow | null>(null);
  isDeleting = $state(false);
  deleteProblem = $state<string | null>(null);
  /** The chat whose title is typed anew. */
  renamed = $state.raw<ChatRow | null>(null);
  renameProblem = $state<string | null>(null);
  /** What went wrong when a chat was archived or brought back. */
  problem = $state.raw<{ chatID: string; title: string; detail: string } | null>(null);

  async setArchived(chatID: string, isArchived: boolean): Promise<void> {
    this.problem = null;
    try {
      await helper.actions.setArchived(chatID, isArchived);
    } catch (error) {
      this.problem = { chatID, title: isArchived ? "Not archived." : "Not restored.", detail: `${describeProblem(error)}.` };
    }
  }

  async archiveSession(sessionID: string): Promise<void> {
    this.problem = null;
    try {
      await helper.actions.archiveSession(sessionID);
    } catch (error) {
      this.problem = { chatID: sessionID, title: "Not archived.", detail: `${describeProblem(error)}.` };
    }
  }

  askForTitle(chat: ChatRow): void {
    this.renameProblem = null;
    this.renamed = chat;
  }

  cancelRename(): void {
    this.renamed = null;
  }

  async rename(chat: ChatRow, title: string): Promise<void> {
    this.renameProblem = null;
    try {
      await helper.actions.renameChat(chat.id, title);
      this.renamed = null;
    } catch (error) {
      this.renameProblem = `Not renamed. ${describeProblem(error)}.`;
    }
  }

  askToDelete(chat: ChatRow): void {
    this.deleteProblem = null;
    this.asked = chat;
  }

  cancelDelete(): void {
    this.asked = null;
  }

  async delete(chat: ChatRow): Promise<void> {
    this.isDeleting = true;
    this.deleteProblem = null;
    try {
      await helper.actions.deleteChat(chat.id);
      if (page.params.id === chat.id) await goto(resolve("/"));
      this.asked = null;
    } catch (error) {
      this.deleteProblem = `Not deleted. ${describeProblem(error)}.`;
    } finally {
      this.isDeleting = false;
    }
  }
}

export const chatFiling = new ChatFiling();
