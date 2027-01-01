import { describeAgentProblem } from "$lib/agents/problems";
import type { AgentChoice } from "$lib/messages/replies";
import type { Agent, Option } from "$lib/messages/rows";

/** A model and the agent that runs it. Two agents can offer the same model. A null model is the agent's own default. */
export interface PickedModel {
  agent: Agent;
  model: string | null;
}

export interface ModelGroup {
  agent: Agent;
  note?: string;
  models: { value: string | null; name: string; isChosen: boolean }[];
}

const defaultName = "Default model";

/** Such as "Opus" and [5, 6] for "Opus 5.6". */
function splitName(name: string): { family: string; version: number[] } {
  const version = /\d+(?:\.\d+)*/.exec(name)?.[0] ?? "";
  return { family: name.replace(version, "").trim(), version: version === "" ? [] : version.split(".").map(Number) };
}

/** By the name of the family, and the newest version first in each. The agent's own default comes before them all. */
function compareModels(first: Option, second: Option): number {
  if (first.value === "default" || second.value === "default") return first.value === "default" ? -1 : 1;
  const [one, two] = [splitName(first.name), splitName(second.name)];
  const byFamily = one.family.localeCompare(two.family);
  if (byFamily !== 0) return byFamily;
  const parts = Math.max(one.version.length, two.version.length);
  for (let part = 0; part < parts; part++) {
    const difference = (two.version[part] ?? 0) - (one.version[part] ?? 0);
    if (difference !== 0) return difference;
  }
  return 0;
}

function groupNote(choice: AgentChoice, chosenAgent: Agent | undefined, hasStarted: boolean): string | undefined {
  if (choice.problem) return describeAgentProblem(choice.problem);
  return hasStarted && choice.agent !== chosenAgent ? "Hands over" : undefined;
}

/** Every model under the agent that runs it. An agent that has not listed its models yet offers its default. */
export function modelGroups(agents: AgentChoice[], chosen: PickedModel | null, hasStarted: boolean): ModelGroup[] {
  return agents.map(choice => {
    const listed: { value: string | null; name: string }[] = choice.options.models.length > 0 ? choice.options.models.toSorted(compareModels) : [{ value: null, name: defaultName }];
    const models = choice.is_available ? listed : [];
    return {
      agent: choice.agent,
      note: groupNote(choice, chosen?.agent, hasStarted),
      models: models.map(({ value, name }) => ({ value, name, isChosen: choice.agent === chosen?.agent && value === chosen.model })),
    };
  });
}

/** Such as "claude opus". Two agents can offer the same model, and each is a favourite by itself. */
export function favouriteKey(agent: Agent, model: string): string {
  return `${agent} ${model}`;
}

/** Takes the favourites out of their groups, in the order of their groups. A group with nothing left has no heading unless it has something to say. */
export function splitFavourites(
  groups: ModelGroup[],
  favourites: ReadonlySet<string>
): { favourites: (Pick<ModelGroup, "agent" | "note"> & { model: ModelGroup["models"][number] })[]; groups: ModelGroup[] } {
  const isFavourite = (agent: Agent, value: string | null) => value !== null && favourites.has(favouriteKey(agent, value));
  return {
    favourites: groups.flatMap(({ agent, note, models }) => models.filter(({ value }) => isFavourite(agent, value)).map(model => ({ agent, note, model }))),
    groups: groups
      .map(group => ({ ...group, models: group.models.filter(({ value }) => !isFavourite(group.agent, value)) }))
      .filter((group, index) => group.models.length > 0 || groups[index].models.length === 0),
  };
}

export function modelName(agents: AgentChoice[], { agent, model }: PickedModel): string {
  const models: Option[] = agents.find(choice => choice.agent === agent)?.options.models ?? [];
  return models.find(option => option.value === model)?.name ?? model ?? defaultName;
}

/** The agents with what a chat's own session offers in place of what its agent offered last. */
export function withSession(agents: AgentChoice[], agent: Agent, options: AgentChoice["options"] | null | undefined): AgentChoice[] {
  if (!options) return agents;
  const saved = agents.find(choice => choice.agent === agent);
  const ownOptions = options.models.length === 0 && saved ? { ...options, models: saved.options.models } : options;
  const own: AgentChoice = {
    ...{ agent, options: ownOptions, commands: [], is_available: true, problem: null, plan: null, version: null, tested_version: null },
    ...{ is_signed_in: null, sign_in_command: null, model: null, effort: null, mode: null },
  };
  if (!saved) return [own, ...agents];
  return agents.map(choice => (choice.agent === agent ? own : choice));
}
