import { expect, test } from "vitest";
import type { FoundServer, McpServer } from "$lib/messages/replies";
import { joinServers } from "./serverRows";

const own = (id: string, name: string): McpServer => ({ id, name, is_on: true, connection: { kind: "command", command: name, arguments: [], variables: [] } });
const found = (name: string, agents: FoundServer["agents"], listedID: string | null = null): FoundServer => ({ name, agents, listed_id: listedID, sharing: "off", has_token: false });

test("a server of jdesk's list that agents have too is one row, and two servers of one name are two", () => {
  const rows = joinServers([own("1", "tides"), own("2", "bells")], [found("tides", ["claude", "codex"], "1"), found("lamps", ["claude"]), found("lamps", ["codex"])]);
  expect(rows.map(({ kind, name, agents }) => [kind, name, agents])).toEqual([
    ["own", "bells", []],
    ["found", "lamps", ["claude"]],
    ["found", "lamps", ["codex"]],
    ["own", "tides", ["claude", "codex"]],
  ]);
  expect(new Set(rows.map(row => row.key)).size).toBe(4);
});
