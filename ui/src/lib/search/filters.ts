import type { ListEntry } from "$lib/chats/listEntries";
import type { Agent } from "$lib/messages/rows";

/** What a search keeps to. Null for no limit. */
export interface SearchFilters {
  projectID: string | null;
  agent: Agent | null;
}

export const noFilters: SearchFilters = { projectID: null, agent: null };

/** Whether a chat is one that the filters keep, for the search in the titles. The helper filters the messages. */
export function isKept({ projectID, agents }: Pick<ListEntry, "projectID" | "agents">, filters: SearchFilters): boolean {
  return (filters.projectID === null || projectID === filters.projectID) && (filters.agent === null || agents.includes(filters.agent));
}

const agents: Agent[] = ["claude", "codex", "antigravity"];

/** Reads a search from the address of its page. A name that is not an agent's is no filter. */
export function readSearch(parameters: URLSearchParams): { text: string; filters: SearchFilters } {
  const agent = agents.find(name => name === parameters.get("agent")) ?? null;
  return { text: parameters.get("text") ?? "", filters: { projectID: parameters.get("project") || null, agent } };
}

/** The part of the page's address after the path. */
export function searchQuery(text: string, { projectID, agent }: SearchFilters = noFilters): string {
  const parameters = new URLSearchParams({ ...(text && { text }), ...(projectID && { project: projectID }), ...(agent && { agent }) });
  return parameters.size === 0 ? "" : `?${parameters}`;
}
