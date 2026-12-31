import { agentNames } from "$lib/chats/labels";
import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { AgentChoice } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

/** The agents and what each one offers. It is kept while another screen is open, so the pickers are there at once. */
class AgentList {
  agents = $state.raw<AgentChoice[]>([]);
  /** The agent that is being checked. */
  checking = $state<Agent | null>(null);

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

  /** Has the helper look for the agent and try its sign-in, then reads the list again. Returns what went wrong, or null. */
  async check(agent: Agent): Promise<string | null> {
    this.checking = agent;
    try {
      await helper.actions.checkAgent(agent);
      return await this.load();
    } catch (error) {
      return `${agentNames[agent]} was not checked. ${describeProblem(error).replace(/\.$/, "")}.`;
    } finally {
      this.checking = null;
    }
  }
}

export const agentList = new AgentList();
