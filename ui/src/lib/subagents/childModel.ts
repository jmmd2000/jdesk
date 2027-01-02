import { modelName } from "$lib/chats/models";
import { agentList } from "$lib/composer/agentList.svelte";
import type { Agent, ChatRow } from "$lib/messages/rows";

/** The name of the model that runs a chat. Without the agents' lists it is the model's own ID. */
export function childModel({ agent, model, effort, child }: Pick<ChatRow, "agent" | "model" | "effort" | "child">): string {
  return withEffort(labelOf(agent, model), child ? effort : null);
}

function labelOf(agent: Agent | null, model: string | null): string {
  return agent === null ? (model ?? "") : modelName(agentList.agents, { agent, model });
}

function withEffort(model: string, effort: string | null): string {
  return model && effort ? `${model}, ${effort}` : model || effort || "";
}

/** Uses the model and effort reported by the parent agent. */
export function subagentModel(agent: Agent | null, model: string | null, effort: string | null): string {
  return withEffort(model === null ? "" : labelOf(agent, model), effort);
}
