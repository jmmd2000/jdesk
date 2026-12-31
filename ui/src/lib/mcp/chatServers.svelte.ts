import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { ChatServers as LoadedServers } from "$lib/messages/replies";

/** The MCP servers of the open chat. */
class ChatServers {
  private loaded = $state.raw<{ chatID: string; reply: LoadedServers } | null>(null);
  private problem = $state.raw<{ chatID: string; text: string } | null>(null);
  /** What the servers were last asked for. */
  private moment = "";
  private newestRequest = 0;

  /** Asks for them, unless they were asked for at this moment of the chat already. */
  async keepUp(chatID: string, moment: string): Promise<void> {
    const wanted = `${chatID} ${moment}`;
    if (wanted === this.moment) return;
    this.moment = wanted;
    await this.load(chatID);
  }

  async load(chatID: string): Promise<void> {
    const request = ++this.newestRequest;
    try {
      const reply = await helper.actions.readChatServers(chatID);
      // Another chat was opened meanwhile, or the servers were asked for again.
      if (request !== this.newestRequest) return;
      this.loaded = { chatID, reply };
      this.problem = null;
    } catch (error) {
      // The next connection reads them again.
      if (request === this.newestRequest && !(error instanceof ConnectionLostError)) this.problem = { chatID, text: `The servers didn't load. ${describeProblem(error)}.` };
    }
  }

  /** Undefined until they are loaded. */
  of(chatID: string): LoadedServers | undefined {
    return this.loaded?.chatID === chatID ? this.loaded.reply : undefined;
  }

  problemOf(chatID: string): string | undefined {
    return this.problem?.chatID === chatID ? this.problem.text : undefined;
  }
}

export const chatServers = new ChatServers();
