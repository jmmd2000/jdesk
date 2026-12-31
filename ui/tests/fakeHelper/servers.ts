import type { ChatServer, McpServer } from "../../src/lib/generated/api.ts";
import { ApiError } from "./apiError.ts";
import { chatIDs } from "./chats.ts";

// The list of MCP servers, with made-up servers in it. The text of a secret is dropped at once, because no page may get it back.

const servers = new Map<string, McpServer>();

function withoutSecrets(server: McpServer): McpServer {
  const { connection } = server;
  const hide = <Value extends { value: string | null; is_secret: boolean }>(values: Value[]) => values.map(value => (value.is_secret ? { ...value, value: null } : value));
  if (connection.kind === "http") return { ...server, connection: { ...connection, headers: hide(connection.headers) } };
  return { ...server, connection: { ...connection, variables: hide(connection.variables) } };
}

export function listServers(): McpServer[] {
  return [...servers.values()];
}

export function saveServer(server: McpServer): void {
  if (!/^[\w-]+$/.test(server.name)) throw new ApiError("bad_params", "a name has only letters, digits, - and _, and at most 64 of them");
  servers.set(server.id, withoutSecrets(server));
}

export function removeServer(id: string): void {
  servers.delete(id);
}

const lanterns: McpServer = {
  id: "lanterns",
  name: "lanterns",
  is_on: true,
  connection: { kind: "http", address: "https://lanterns.example/mcp", headers: [{ name: "Authorization", value: null, is_secret: true }] },
};
const tides: McpServer = {
  id: "tides",
  name: "tides",
  is_on: false,
  connection: { kind: "command", command: "npx", arguments: ["-y", "tide-tables", "--station", "North pier"], variables: [{ name: "TIDES_PLACE", value: "pier", is_secret: false }] },
};
for (const server of [lanterns, tides]) servers.set(server.id, server);

/** Servers of each origin and state, with a long name and a server that only its calls tell of. */
const alertServers: ChatServer[] = [
  {
    ...{ name: "harbour-log", origin: "agent", state: null },
    tools: [
      { name: "read_entries", calls: 12 },
      { name: "find_ship", calls: 1 },
    ],
  },
  { name: "weather-stations-of-the-north-coast", origin: "agent", state: null, tools: [{ name: "list_readings_between_two_dates_for_station", calls: 3 }] },
  { name: "paint-shop", origin: "agent", state: null, tools: [] },
  { name: "lanterns", origin: "jdesk", state: "needs_sign_in", tools: [] },
  { name: "buoys", origin: "jdesk", state: "failed", tools: [] },
  { name: "plugin_charts_maps", origin: null, state: null, tools: [{ name: "draw", calls: 2 }] },
];

export function readChatServers(chatID: string): ChatServer[] {
  return chatID === chatIDs.tideAlerts ? alertServers : [];
}
