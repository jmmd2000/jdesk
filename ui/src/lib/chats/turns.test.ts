import { expect, test } from "vitest";
import { RowStore } from "$lib/data/rowStore";
import type { TurnRow } from "$lib/messages/rows";
import { findRunningTurn } from "./turns";

const segment = {
  change: 1,
  position: 0,
  agent: "codex",
  source: "live",
  fork_of: null,
  read_short: false,
  messages_only: false,
  hidden: false,
  options: null,
  commands: null,
  started_at: 0,
} as const;

function turn(id: string, status: TurnRow["status"], startedAt: number, segmentID = "segment-1"): { table: "turn"; row: TurnRow } {
  return { table: "turn", row: { id, change: 1, segment_id: segmentID, position: startedAt, kind: "prompt", status, stalled: false, error: null, started_at: startedAt } };
}

test("the turn that runs is the chat's own, and not one that ended or one of another chat", () => {
  const store = new RowStore();
  store.apply([
    { table: "segment", row: { ...segment, id: "segment-1", chat_id: "chat-1" } },
    { table: "segment", row: { ...segment, id: "segment-2", chat_id: "chat-2" } },
    turn("ended", "ended", 1),
    turn("other", "running", 3, "segment-2"),
  ]);
  expect(findRunningTurn(store.chatRows("chat-1"))).toBeUndefined();
  store.apply([turn("running", "running", 2)]);
  expect(findRunningTurn(store.chatRows("chat-1"))?.id).toBe("running");
});
