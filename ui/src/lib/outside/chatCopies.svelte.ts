import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";
import { FolderTrust } from "$lib/trust/folderTrust.svelte";

/** Continues chats from outside in a copy, from wherever a chat is shown. The question about the folder shows over the chat's message box. */
class ChatCopies {
  readonly trust = new FolderTrust();
  /** The chat that was asked for last. */
  chatID = $state<string | null>(null);
  problem = $state<string | null>(null);

  /** Returns whether the chat goes on in a copy now. */
  async make({ id, folder, agent }: ChatRow): Promise<boolean> {
    if (agent === null) return false;
    this.trust.request?.answer(false);
    this.chatID = id;
    this.problem = null;
    if (page.params.id !== id) await goto(resolve("/chat/[id]", { id }));
    try {
      const isMade = await this.trust.run(folder, agent, async () => {
        await helper.actions.forkOutside(id);
        return true;
      });
      return isMade !== null;
    } catch (error) {
      this.problem = `Not continued. ${describeProblem(error)}.`;
      return false;
    }
  }
}

export const chatCopies = new ChatCopies();
