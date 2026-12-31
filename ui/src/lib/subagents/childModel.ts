import { modelName } from "$lib/chats/models";
import { agentList } from "$lib/composer/agentList.svelte";
import type { Agent, ChatRow } from "$lib/messages/rows";

/** The name of the model that runs a chat. Without the agents' lists it is the model's own ID. */
export function childModel({ agent, model }: Pick<ChatRow, "agent" | "model">): string {
  return agent === null ? (model ?? "") : modelName(agentList.agents, { agent, model });
}

/** Empty when the agent doesn't say which model runs its subagent. */
export function subagentModel(agent: Agent | null, model: string | null): string {
  return model === null ? "" : childModel({ agent, model });
}
