import type { Agent } from "$lib/messages/rows";

/** What is looked for: everything, or one kind of thing. */
export type SearchKind = "all" | ResultKind;
export type ResultKind = "chats" | "messages" | "artefacts";
export type SearchTime = "week" | "month" | "year";

/** What a search keeps to. Null for no limit. */
export interface SearchFilters {
  projectID: string | null;
  agent: Agent | null;
  time: SearchTime | null;
}

export interface WantedSearch {
  text: string;
  kind: SearchKind;
  filters: SearchFilters;
}

export const noFilters: SearchFilters = { projectID: null, agent: null, time: null };

const day = 24 * 60 * 60_000;
const daysBack: Record<SearchTime, number> = { week: 7, month: 31, year: 366 };

/** The earliest time that the filter keeps. */
export function timeStart(time: SearchTime | null, now: number): number | null {
  return time === null ? null : now - daysBack[time] * day;
}

interface Filterable {
  projectID: string | null;
  /** Those that the chat used. */
  agents: Agent[];
  at: number;
}

/** Whether the filters keep a chat or an artefact. The helper filters the messages. */
export function isKept({ projectID, agents, at }: Filterable, filters: SearchFilters, now: number): boolean {
  const start = timeStart(filters.time, now);
  if (filters.projectID !== null && projectID !== filters.projectID) return false;
  if (filters.agent !== null && !agents.includes(filters.agent)) return false;
  return start === null || at >= start;
}

const kinds: ResultKind[] = ["chats", "messages", "artefacts"];
const agents: Agent[] = ["claude", "codex", "antigravity"];
const times: SearchTime[] = ["week", "month", "year"];

/** Reads a search from the address of its page. A name that is not known is left out. */
export function readSearch(parameters: URLSearchParams): WantedSearch {
  const known = <Name extends string>(names: Name[], parameter: string) => names.find(name => name === parameters.get(parameter)) ?? null;
  return {
    text: parameters.get("text") ?? "",
    kind: known(kinds, "kind") ?? "all",
    filters: { projectID: parameters.get("project") || null, agent: known(agents, "agent"), time: known(times, "time") },
  };
}

/** The part of the page's address after the path. */
export function searchQuery({ text, kind, filters: { projectID, agent, time } }: WantedSearch): string {
  const parameters = new URLSearchParams({
    ...(text && { text }),
    ...(kind !== "all" && { kind }),
    ...(projectID && { project: projectID }),
    ...(agent && { agent }),
    ...(time && { time }),
  });
  return parameters.size === 0 ? "" : `?${parameters}`;
}
