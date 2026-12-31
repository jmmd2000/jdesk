import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { ChatServer } from "$lib/messages/replies";

/** The MCP servers of the open chat. */
class ChatServers {
  private loaded = $state.raw<{ chatID: string; servers: ChatServer[] } | null>(null);
  private problem = $state.raw<{ chatID: string; text: string } | null>(null);
  /** What the servers were last asked for. */
  private moment = "";

  /** Asks for them, unless they were asked for at this moment of the chat already. */
  async keepUp(chatID: string, moment: string): Promise<void> {
    const wanted = `${chatID} ${moment}`;
    if (wanted === this.moment) return;
    this.moment = wanted;
    await this.load(chatID);
  }

  async load(chatID: string): Promise<void> {
    try {
      const servers = await helper.actions.readChatServers(chatID);
      // Another chat was opened meanwhile.
      if (!this.moment.startsWith(`${chatID} `)) return;
      this.loaded = { chatID, servers };
      this.problem = null;
    } catch (error) {
      // The next connection reads them again.
      if (!(error instanceof ConnectionLostError)) this.problem = { chatID, text: `The servers didn't load. ${describeProblem(error)}.` };
    }
  }

  /** Undefined until they are loaded. */
  of(chatID: string): ChatServer[] | undefined {
    return this.loaded?.chatID === chatID ? this.loaded.servers : undefined;
  }

  problemOf(chatID: string): string | undefined {
    return this.problem?.chatID === chatID ? this.problem.text : undefined;
  }
}

export const chatServers = new ChatServers();
