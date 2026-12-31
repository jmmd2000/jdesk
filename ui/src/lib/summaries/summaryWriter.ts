import { agentNames } from "$lib/chats/labels";
import { modelName } from "$lib/chats/models";
import { agentList } from "$lib/composer/agentList.svelte";
import type { SummaryRow } from "$lib/messages/rows";

/** Who wrote a summary: the model, or the agent when no model is known. */
export function summaryWriter({ agent, model }: Pick<SummaryRow, "agent" | "model">): string {
  return model === null ? agentNames[agent] : modelName(agentList.agents, { agent, model });
}
