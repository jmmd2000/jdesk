import type { AgentSetup } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

/** Something that some of the agents lack, or have in another form. */
export interface Difference {
  kind: "instructions" | "skill" | "server";
  /** The skill's or the server's name. */
  name: string;
  problem: "missing" | "differs";
  agents: Agent[];
}

/** Every name that at least one agent has, in order of the alphabet. */
function allNames(lists: string[][]): string[] {
  return [...new Set(lists.flat())].sort((first, second) => first.localeCompare(second));
}

export function skillNames(setups: AgentSetup[]): string[] {
  return allNames(setups.map(setup => setup.skills));
}

export function serverNames(setups: AgentSetup[]): string[] {
  return allNames(setups.map(setup => setup.servers.map(server => server.name)));
}

/** What to look at: a skill or a server that not every agent has, and instructions that are missing or not the same. */
export function findDifferences(setups: AgentSetup[]): Difference[] {
  const agentsWhere = (isMatch: (setup: AgentSetup) => boolean) => setups.filter(isMatch).map(setup => setup.agent);
  const differences: Difference[] = [
    { kind: "instructions", name: "Instructions", problem: "missing", agents: agentsWhere(setup => setup.instructions.state === "missing") },
    { kind: "instructions", name: "Instructions", problem: "differs", agents: agentsWhere(setup => setup.instructions.state === "differs") },
    ...skillNames(setups).map((name): Difference => ({ kind: "skill", name, problem: "missing", agents: agentsWhere(setup => !setup.skills.includes(name)) })),
    ...serverNames(setups).map((name): Difference => ({ kind: "server", name, problem: "missing", agents: agentsWhere(setup => !setup.servers.some(server => server.name === name)) })),
  ];
  return differences.filter(difference => difference.agents.length > 0);
}
