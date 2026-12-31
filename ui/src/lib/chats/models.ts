import type { AgentChoice } from "$lib/messages/replies";
import type { Agent, Option } from "$lib/messages/rows";

/** A model and the agent that runs it. Two agents can offer the same model. A null model is the agent's own default. */
export interface PickedModel {
  agent: Agent;
  model: string | null;
}

interface ModelGroup {
  agent: Agent;
  note?: string;
  models: { value: string | null; name: string; isChosen: boolean }[];
}

const defaultName = "Default model";

function groupNote(choice: AgentChoice, chosenAgent: Agent, hasStarted: boolean): string | undefined {
  if (!choice.is_available) return "Not installed";
  return hasStarted && choice.agent !== chosenAgent ? "Hands over" : undefined;
}

/** Every model under the agent that runs it. An agent that has not listed its models yet offers its default. */
export function modelGroups(agents: AgentChoice[], chosen: PickedModel, hasStarted: boolean): ModelGroup[] {
  return agents.map(choice => {
    const listed: { value: string | null; name: string }[] = choice.options.models.length > 0 ? choice.options.models : [{ value: null, name: defaultName }];
    const models = choice.is_available ? listed : [];
    return {
      agent: choice.agent,
      note: groupNote(choice, chosen.agent, hasStarted),
      models: models.map(({ value, name }) => ({ value, name, isChosen: choice.agent === chosen.agent && value === chosen.model })),
    };
  });
}

export function modelName(agents: AgentChoice[], { agent, model }: PickedModel): string {
  const models: Option[] = agents.find(choice => choice.agent === agent)?.options.models ?? [];
  return models.find(option => option.value === model)?.name ?? model ?? defaultName;
}

/** The agents with what a chat's own session offers in place of what its agent offered last. */
export function withSession(agents: AgentChoice[], agent: Agent, options: AgentChoice["options"] | null | undefined): AgentChoice[] {
  if (!options) return agents;
  const own: AgentChoice = { agent, is_available: true, options, commands: [], model: null, effort: null, mode: null };
  if (!agents.some(choice => choice.agent === agent)) return [own, ...agents];
  return agents.map(choice => (choice.agent === agent ? own : choice));
}
