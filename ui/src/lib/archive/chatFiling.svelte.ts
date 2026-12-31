import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";
import { passingMessages, type PassingMessage } from "$lib/shell/passingMessage.svelte";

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

  /** The chats that "Undo" brings back: those that were archived while its message was in view. An ID can be that of a session. */
  private undoableIDs: string[] = [];
  private undoMessage: PassingMessage | null = null;

  async setArchived(chatID: string, isArchived: boolean): Promise<void> {
    this.problem = null;
    try {
      await helper.actions.setArchived(chatID, isArchived);
      if (isArchived) this.offerUndo([...this.stillUndoable(), chatID]);
      else if (this.stillUndoable().includes(chatID)) this.offerUndo(this.undoableIDs.filter(id => id !== chatID));
    } catch (error) {
      this.problem = { chatID, title: isArchived ? "Not archived." : "Not restored.", detail: `${describeProblem(error)}.` };
    }
  }

  async archiveSession(sessionID: string): Promise<void> {
    this.problem = null;
    try {
      await helper.actions.archiveSession(sessionID);
      this.offerUndo([...this.stillUndoable(), sessionID]);
    } catch (error) {
      this.problem = { chatID: sessionID, title: "Not archived.", detail: `${describeProblem(error)}.` };
    }
  }

  private stillUndoable(): string[] {
    return this.undoMessage !== null && passingMessages.current === this.undoMessage ? this.undoableIDs : [];
  }

  private offerUndo(ids: string[]): void {
    this.undoableIDs = ids;
    if (ids.length === 0) return passingMessages.close();
    this.undoMessage = { text: ids.length === 1 ? "Archived" : `${ids.length} chats archived`, action: { label: "Undo", run: () => void this.undo(ids) } };
    passingMessages.show(this.undoMessage);
  }

  private async undo(ids: string[]): Promise<void> {
    passingMessages.close();
    try {
      // A session became a chat when it was archived.
      for (const id of ids) await helper.actions.setArchived(helper.rows.findOutsideSession(id)?.chat_id ?? id, false);
    } catch (error) {
      passingMessages.show({ text: `Not restored. ${describeProblem(error)}.` });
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
