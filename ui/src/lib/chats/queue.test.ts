import { expect, test } from "vitest";
import type { ChatRows } from "$lib/data/rowStore";
import type { TurnRow } from "$lib/messages/rows";
import { chatRow } from "$lib/messages/testRows";
import { startingPrompt, waitingMessages } from "./queue";

const queue = [
  { id: "a", text: "First", attachments: [], goes_in: false },
  { id: "b", text: "Second", attachments: [], goes_in: false },
];

function rowsWithTurns(...turns: Partial<TurnRow>[]): ChatRows {
  const rows = turns.map((columns, index): TurnRow => ({
    id: `turn-${index}`,
    change: 1,
    segment_id: "segment",
    position: index,
    kind: "prompt",
    status: "ended",
    stalled: false,
    error: null,
    started_at: index,
    ...columns,
  }));
  return {
    segments: [
      {
        id: "segment",
        change: 1,
        chat_id: "chat-1",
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
      },
    ],
    turns: new Map(rows.map(turn => [turn.id, turn])),
    ...{ messages: [], toolCalls: [], subagents: [], children: [], approvals: [], questions: [], artefacts: [] },
  };
}

test("a hold with no messages left shows nothing", () => {
  expect(waitingMessages(chatRow({ queue_held: true }), rowsWithTurns())).toBeNull();
});

test("messages wait in order while a turn runs, whatever the turn before did", () => {
  const waiting = waitingMessages(chatRow({ queue, state: "working" }), rowsWithTurns({ status: "failed" }, { status: "running" }));
  expect(waiting).toEqual({ isHeld: false, label: "Waiting to send", prompts: queue });
});

test("the first message is not waiting while its agent starts, and the ones after it are", () => {
  const chat = chatRow({ queue, state: "working" });
  const rows = rowsWithTurns({ status: "ended" });
  expect(startingPrompt(chat, rows)).toBe(queue[0]);
  expect(waitingMessages(chat, rows)?.prompts).toEqual([queue[1]]);
  expect(startingPrompt(chat, rowsWithTurns({ status: "running" }))).toBeNull();
  expect(startingPrompt({ ...chat, queue_held: true }, rows)).toBeNull();
});

test("held messages name the end of this chat's newest turn, also when the clock was put back before it", () => {
  const rows = rowsWithTurns({ status: "failed", started_at: 9 }, { status: "cancelled", started_at: 5 }, { status: "cut_short", started_at: 20, segment_id: "another-chat" });
  expect(waitingMessages(chatRow({ queue, queue_held: true }), rows)?.label).toBe("Held because the turn was cancelled");
});

test("a start that failed is the reason, and not the turn before it", () => {
  const chat = chatRow({ queue, queue_held: true, last_error: "Not found" });
  expect(waitingMessages(chat, rowsWithTurns({ status: "failed" }))?.label).toBe("Held because the agent didn't start");
});
