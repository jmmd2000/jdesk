import { agentMode } from "$lib/chats/modes";
import type { PickedModel } from "$lib/chats/models";
import type { AgentChoice, NewChatSettings } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

interface Picks {
  model: PickedModel | null;
  effort: string | null;
  mode: string | null;
}

interface StartingChoice {
  agent: Agent;
  model: string | null;
  effort: string | null;
  mode: string | null;
}

/** The model of the settings, if its agent can be started. */
function usualModel(agents: AgentChoice[], settings: NewChatSettings | undefined): PickedModel | null {
  const model = settings?.model ?? null;
  return agents.some(choice => choice.agent === model?.agent && choice.is_available) ? model : null;
}

/** The last chat's agent, or the first one that can be started. */
function lastModel(agents: AgentChoice[], lastAgent: Agent | null | undefined): PickedModel {
  const available = agents.filter(choice => choice.is_available);
  const choice = available.find(({ agent }) => agent === lastAgent) ?? available.at(0);
  return { agent: choice?.agent ?? "claude", model: choice?.model ?? null };
}

/** An effort level belongs to the model it was set with. */
function usualEffort(settings: NewChatSettings | undefined, chosen: PickedModel, usual: PickedModel | null): string | null {
  const isUsual = usual?.agent === chosen.agent && usual.model === chosen.model;
  return isUsual ? (settings?.effort ?? null) : null;
}

/** The mode of the settings, or the one that asks first where the agent doesn't have it. */
function usualMode(settings: NewChatSettings | undefined, choice: AgentChoice | undefined): string | null {
  if (!choice) return null;
  return (settings && agentMode(choice.agent, settings.mode, choice.options.modes)) ?? choice.mode;
}

/**
 * What a new chat starts with: what was picked for it, then the settings, then what the agent used last. `lastAgent` is the agent of the
 * newest chat. A setting that the agent can't follow now is passed over.
 */
export function startingChoice(agents: AgentChoice[], lastAgent: Agent | null | undefined, settings: NewChatSettings | undefined, picks: Picks): StartingChoice {
  const usual = usualModel(agents, settings);
  const { agent, model } = picks.model ?? usual ?? lastModel(agents, lastAgent);
  const choice = agents.find(candidate => candidate.agent === agent);
  return { agent, model, effort: picks.effort ?? usualEffort(settings, { agent, model }, usual) ?? choice?.effort ?? null, mode: picks.mode ?? usualMode(settings, choice) ?? null };
}
