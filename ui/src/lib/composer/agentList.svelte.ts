import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { AgentChoice } from "$lib/messages/replies";

/** The agents and what each one offers. It is kept while another screen is open, so the pickers are there at once. */
class AgentList {
  agents = $state.raw<AgentChoice[]>([]);

  /** Reads the list again. Returns what went wrong, or null. */
  async load(): Promise<string | null> {
    try {
      this.agents = await helper.actions.listAgents();
      return null;
    } catch (error) {
      // The next connection reads it again.
      if (error instanceof ConnectionLostError) return null;
      return `The agents didn't load. ${describeProblem(error)}.`;
    }
  }
}

export const agentList = new AgentList();
