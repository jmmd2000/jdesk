import type { Agent, ChatServersReply, FoundServer, McpServer, ServerImage } from "../../src/lib/generated/api.ts";
import { ApiError } from "./apiError.ts";
import { readMimeType } from "../../src/lib/chats/attachments.ts";
import { chatIDs } from "./chats.ts";
import { readBytes } from "./content.ts";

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

/** The servers in the agents' own configs: one of each state, and two with one name. */
const found: FoundServer[] = [
  { name: "chart-room", agents: ["codex"], listed_id: null, sharing: "missing_variable", has_token: false },
  { name: "compass", agents: ["claude", "codex", "antigravity"], listed_id: null, sharing: "not_needed", has_token: false },
  { name: "harbour", agents: ["claude"], listed_id: null, sharing: "on", has_token: true },
  { name: "lanterns", agents: ["antigravity"], listed_id: "lanterns", sharing: "not_needed", has_token: true },
  { name: "ship-log-of-the-whole-north-coast", agents: ["claude"], listed_id: null, sharing: "needs_sign_in", has_token: false },
  { name: "signals", agents: ["claude"], listed_id: null, sharing: "off", has_token: false },
  { name: "signals", agents: ["codex"], listed_id: null, sharing: "off", has_token: true },
  { name: "tide-tables", agents: ["claude", "codex"], listed_id: null, sharing: "off", has_token: false },
  { name: "weather", agents: ["antigravity"], listed_id: null, sharing: "unsupported", has_token: false },
];

export function findServers(): FoundServer[] {
  const isTaken = (server: FoundServer) => found.some(other => other !== server && other.name === server.name && other.sharing === "on");
  return found.map(server => (server.sharing === "off" && isTaken(server) ? { ...server, sharing: "name_taken" } : server));
}

export function shareServer(name: string, agent: Agent, isOn: boolean): void {
  const place = findServers().findIndex(server => server.name === name && server.agents.includes(agent));
  if (place < 0 || !["on", "off"].includes(findServers()[place].sharing)) throw new ApiError("bad_params", "this server can't be used in every agent");
  found[place] = { ...found[place], sharing: isOn ? "on" : "off" };
}

/** The hash of each image, by the name of its server. */
const images = new Map<string, string>();

export function listServerImages(): ServerImage[] {
  return [...images].map(([server, hash]) => ({ server, hash }));
}

export function setServerImage(server: string, hash: string | null): void {
  if (hash === null) {
    images.delete(server);
    return;
  }
  const bytes = readBytes(hash);
  if (!bytes) throw new ApiError("content_missing");
  if (!readMimeType(bytes)?.startsWith("image/")) throw new ApiError("bad_params", "the file is not a PNG, JPEG, WebP or GIF image");
  images.set(server, hash);
}

/** A list of the calls in each turn, as the helper gives them. */
function inTurns(calls: number[]): { turn: number; calls: number }[] {
  return calls.map((calls, index) => ({ turn: index + 1, calls })).filter(turn => turn.calls > 0);
}

/** Servers of each origin and state, with a long name and a server that only its calls tell of. */
const alertServers: ChatServersReply["servers"] = [
  {
    ...{ name: "harbour-log", origin: "agent", state: null },
    tools: [
      { name: "read_entries", calls: 12 },
      { name: "find_ship", calls: 1 },
    ],
    turns: inTurns([0, 0, 3, 1, 0, 0, 0, 5, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]),
  },
  { name: "weather-stations-of-the-north-coast", origin: "agent", state: null, tools: [{ name: "list_readings_between_two_dates_for_station", calls: 3 }], turns: inTurns([0, 1, 0, 0, 0, 2]) },
  { name: "paint-shop", origin: "agent", state: null, tools: [], turns: [] },
  { name: "lanterns", origin: "jdesk", state: "needs_sign_in", tools: [], turns: [] },
  { name: "buoys", origin: "jdesk", state: "failed", tools: [], turns: [] },
  { name: "plugin_charts_maps", origin: null, state: null, tools: [{ name: "draw", calls: 2 }], turns: [{ turn: 20, calls: 2 }] },
];

export function readChatServers(chatID: string): ChatServersReply {
  return { servers: chatID === chatIDs.tideAlerts ? alertServers : [], turns: 20 };
}
