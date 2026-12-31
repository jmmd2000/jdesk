import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { Usage } from "$lib/messages/replies";

/** The newest usage figures. They are kept while the panel is moved or closed, so it opens with them. */
class UsageFigures {
  usage = $state.raw<Usage | null>(null);
  problem = $state.raw<string | null>(null);
  /** The chat that `usage.chat` is about. */
  chatID = $state.raw<string | null>(null);
  private wantedChatID: string | null = null;

  async load(chatID: string | null): Promise<void> {
    this.wantedChatID = chatID;
    try {
      const usage = await helper.actions.readUsage(chatID);
      // Another chat was opened meanwhile.
      if (this.wantedChatID !== chatID) return;
      this.usage = usage;
      this.chatID = chatID;
      this.problem = null;
    } catch (error) {
      // The next connection reads them again.
      if (error instanceof ConnectionLostError) return;
      if (this.wantedChatID === chatID) this.problem = `The usage didn't load. ${describeProblem(error)}.`;
    }
  }
}

export const usageFigures = new UsageFigures();
