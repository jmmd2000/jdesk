import type { FoundServer, McpServer } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

/** A row of the one list of servers: a server of jdesk's own, or one that agents have by themselves. */
export type ServerRow = { key: string; name: string; agents: Agent[] } & ({ kind: "own"; server: McpServer } | { kind: "found"; server: FoundServer });

/** Joins both lists in the order of the names. An own server that agents have too is one row, with their marks. */
export function joinServers(own: McpServer[], found: FoundServer[]): ServerRow[] {
  const rows: ServerRow[] = own.map(server => {
    const agents = found.filter(other => other.listed_id === server.id).flatMap(other => other.agents);
    return { kind: "own", key: server.id, name: server.name, agents, server };
  });
  for (const server of found) {
    if (server.listed_id !== null) continue;
    rows.push({ kind: "found", key: `${server.name} ${server.agents.join(" ")}`, name: server.name, agents: server.agents, server });
  }
  return rows.sort((first, second) => first.name.localeCompare(second.name));
}

/** Why a server of an agent has no switch. One that every agent has needs none. */
export const obstacleLabels: Partial<Record<FoundServer["sharing"], string>> = {
  name_taken: "Name taken by another server",
  needs_sign_in: "Needs its own sign-in",
  missing_variable: "Its variable isn't set",
  unsupported: "Other agents can't use it",
};
