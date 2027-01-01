import { hasCode } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { FolderInspection } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

export interface TrustRequest {
  agent: Agent;
  inspection: FolderInspection;
  answer: (isTrusted: boolean) => void;
}

/** Asks about a folder when the helper refuses to start an agent in it, because the folder makes the agent run something unasked. */
export class FolderTrust {
  /** The question to show, while it waits. */
  request = $state.raw<TrustRequest | null>(null);

  /**
   * Runs an action that can start an agent. If the folder is not trusted it shows what the folder would run, and tries again
   * after a yes. Returns null after a no.
   */
  async run<Result>(folder: string, agent: Agent, action: () => Promise<Result>, onRefused?: () => void): Promise<Result | null> {
    try {
      return await action();
    } catch (error) {
      if (!hasCode(error, "folder_not_trusted")) throw error;
    }
    onRefused?.();
    const inspection = await helper.actions.inspectFolder(folder, agent);
    if (!(await this.ask(inspection, agent))) return null;
    try {
      await helper.actions.trustFolder(inspection, agent);
    } catch (error) {
      // The list changed while it was on screen. The next try shows the new one.
      if (!hasCode(error, "folder_changed")) throw error;
    }
    return this.run(folder, agent, action, onRefused);
  }

  /** An open question is answered with a no, because the new one takes its place. */
  private ask(inspection: FolderInspection, agent: Agent): Promise<boolean> {
    this.request?.answer(false);
    return new Promise(resolve => {
      this.request = {
        agent,
        inspection,
        answer: isTrusted => {
          this.request = null;
          resolve(isTrusted);
        },
      };
    });
  }
}
