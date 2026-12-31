import type { Agent, Option } from "$lib/messages/rows";

/** What an agent may do without asking, in the same words for every agent. The first one asks the most, and planning stands apart. */
export const sharedModes = ["ask", "edits", "auto", "full", "plan"] as const;
export type SharedMode = (typeof sharedModes)[number];

export const modeNames: Record<SharedMode, string> = { ask: "Ask first", edits: "Accept edits", auto: "Auto", full: "Full access", plan: "Plan" };

/** Each agent's own ID of a mode. One that is missing is a mode the agent does not have. */
const agentModes: Record<Agent, Partial<Record<SharedMode, string>>> = {
  claude: { ask: "default", edits: "acceptEdits", auto: "auto", full: "bypassPermissions", plan: "plan" },
  codex: { ask: "read-only", edits: "workspace-write", auto: "agent", full: "agent-full-access", plan: "plan" },
  antigravity: { ask: "default", edits: "accept-edits", auto: "auto", plan: "plan" },
};

/** Where a mode does more than its name says. */
const notes: Partial<Record<Agent, Partial<Record<SharedMode, string>>>> = {
  antigravity: { edits: "Also outside the folder", auto: "Also outside the folder" },
};

export interface ModeOption extends Option {
  note?: string;
}

function findShared(agent: Agent, mode: string): SharedMode | undefined {
  return sharedModes.find(shared => agentModes[agent][shared] === mode);
}

/** The modes that an agent offers, under their shared names and in one order. A mode with no shared name comes last, as the agent named it. */
export function modeOptions(agent: Agent, offered: Option[]): ModeOption[] {
  const shared = sharedModes.flatMap((name): ModeOption[] => {
    const option = offered.find(({ value }) => value === agentModes[agent][name]);
    return option ? [{ value: option.value, name: modeNames[name], note: notes[agent]?.[name] }] : [];
  });
  return [...shared, ...offered.filter(({ value }) => findShared(agent, value) === undefined)];
}

/** The agent's own ID of a shared mode, or null when it doesn't offer that one. */
export function agentMode(agent: Agent, mode: SharedMode, offered: Option[]): string | null {
  return offered.find(({ value }) => value === agentModes[agent][mode])?.value ?? null;
}

/** The same mode in another agent, or null when that agent does not have it. */
export function convertMode(from: Agent, mode: string, to: Agent): string | null {
  const shared = findShared(from, mode);
  return (shared && agentModes[to][shared]) ?? null;
}
