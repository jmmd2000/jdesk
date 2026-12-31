import { describe, expect, test } from "vitest";
import type { ChatRows } from "$lib/data/rowStore";
import type { Agent, ApprovalRow, MessageRow, SegmentRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { buildThread } from "./thread";

function segment(id: string, position: number, agent: Agent, columns: Partial<SegmentRow> = {}): SegmentRow {
  return { id, change: 1, chat_id: "chat", position, agent, hidden: false, options: null, commands: null, started_at: 0, ...columns };
}

function turn(id: string, segmentID: string, columns: Partial<TurnRow> = {}): TurnRow {
  return { id, change: 1, segment_id: segmentID, status: "ended", stalled: false, error: null, started_at: 0, ...columns };
}

function message(id: string, turnID: string, position: number, columns: Partial<MessageRow> = {}): MessageRow {
  return { id, change: 1, turn_id: turnID, chat_id: "chat", position, role: "agent", subagent_id: null, text: id, attachments: [], final: true, ...columns };
}

function toolCall(id: string, turnID: string, position: number, columns: Partial<ToolCallRow> = {}): ToolCallRow {
  return {
    ...{ id, change: 1, turn_id: turnID, chat_id: "chat", position, subagent_id: null, subagent_title: null, kind: "read", title: id, status: "completed" },
    ...{ locations: [], diffs: [], long_running: false, started_at: 0, ended_at: 1 },
    ...columns,
  };
}

const options = [
  { optionId: "yes", name: "Yes", kind: "allow_once" },
  { optionId: "no", name: "No", kind: "reject_once" },
];

function approval(id: string, position: number, columns: Partial<ApprovalRow> = {}): ApprovalRow {
  return {
    ...{ id, change: 1, turn_id: "one", chat_id: "chat", position, tool_call_id: null, subagent_title: null, asked_at: 0, answered_at: null },
    ...{ kind: "execute", title: id, command: null, locations: [], options, answer: null },
    ...columns,
  };
}

function rows(parts: { segments: SegmentRow[]; turns: TurnRow[]; messages?: MessageRow[]; toolCalls?: ToolCallRow[]; approvals?: ApprovalRow[] }): ChatRows {
  const turns = new Map(parts.turns.map(row => [row.id, row]));
  return { segments: parts.segments, turns, messages: parts.messages ?? [], toolCalls: parts.toolCalls ?? [], approvals: parts.approvals ?? [], questions: [], artefacts: [] };
}

function outline(chatRows: ChatRows, hasOlder = false): string[] {
  return buildThread(chatRows, hasOlder).map(item => `${item.type} ${item.key}`);
}

describe("the segment line", () => {
  const segments = [segment("first", 0, "claude"), segment("second", 1, "claude"), segment("third", 2, "codex")];
  const turns = [turn("one", "first"), turn("two", "second"), turn("three", "third")];
  const messages = [message("a", "one", 1), message("b", "two", 2), message("c", "three", 3)];

  test("shows where the chat starts and where another agent takes over", () => {
    expect(outline(rows({ segments, turns, messages }))).toEqual(["segment first", "reply a", "reply b", "segment third", "reply c"]);
  });

  test("waits at the top while the segment may start further up", () => {
    expect(outline(rows({ segments, turns, messages: messages.slice(2) }), true)).toEqual(["reply c"]);
  });

  test("a hidden segment leaves out its turns and doesn't count as the agent before", () => {
    const withHidden = [segments[0], segment("second", 1, "codex", { hidden: true }), segment("third", 2, "claude")];
    expect(outline(rows({ segments: withHidden, turns, messages }))).toEqual(["segment first", "reply a", "reply c"]);
  });
});

test("an artefact has one line in each turn that changed it, at the last version of that turn", () => {
  const version = (position: number, turnID: string | null) => ({ id: `v${position}`, change: 1, artefact_id: "art", turn_id: turnID, position, content_hash: "", size: 1, seen_at: position });
  const artefact = {
    row: { id: "art", change: 1, chat_id: "chat", path: "flow.html", kind: "html" as const, scripts_allowed: false, created_at: 0 },
    versions: [version(1, "one"), version(2, "one"), version(3, null), version(4, "two")],
  };
  const turns = [turn("one", "only"), turn("two", "only")];
  const chatRows = { ...rows({ segments: [segment("only", 1, "codex")], turns, messages: [message("a", "one", 1), message("b", "two", 2)] }), artefacts: [artefact] };
  const lines = buildThread(chatRows, true).map(item => (item.type === "artefact" ? `version ${item.version.position}` : item.key));
  expect(lines).toEqual(["a", "version 2", "b", "version 4"]);
});

describe("a turn", () => {
  const segments = [segment("only", 1, "codex")];

  test("thoughts go under the reply that follows them, and thoughts with no reply yet stand alone", () => {
    const messages = [message("t1", "one", 1, { role: "thought" }), message("t2", "one", 2, { role: "thought" }), message("a", "one", 3), message("t3", "one", 4, { role: "thought" })];
    const items = buildThread(rows({ segments, turns: [turn("one", "only")], messages }), true);
    expect(items).toEqual([
      { type: "reply", key: "a", text: "a", thoughts: ["t1", "t2"] },
      { type: "thoughts", key: "t3", thoughts: ["t3"] },
    ]);
  });

  test("a call with no end is running only while its turn is", () => {
    const toolCalls = [toolCall("done", "one", 1), toolCall("open", "one", 2, { ended_at: null })];
    const live = rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls });
    const cut = rows({ segments, turns: [turn("one", "only", { status: "cut_short" })], toolCalls });
    expect(outline(live, true)).toEqual(["tools one-tools", "runningTool open"]);
    expect(outline(cut, true)).toEqual(["tools one-tools", "ending one-end"]);
  });

  test("a subagent's messages and calls are counted and not drawn", () => {
    const messages = [message("a", "one", 1), message("inner", "one", 2, { subagent_id: "helper-1" })];
    const toolCalls = [toolCall("x", "one", 3, { subagent_id: "helper-1" }), toolCall("y", "one", 4, { subagent_id: "helper-2" })];
    const items = buildThread(rows({ segments, turns: [turn("one", "only")], messages, toolCalls }), true);
    expect(items).toEqual([
      { type: "reply", key: "a", text: "a", thoughts: [] },
      { type: "tools", key: "one-tools", toolCalls: [], subagentCount: 2 },
    ]);
  });

  test("an approval that waits stands in for its call, at the end of the turn", () => {
    const toolCalls = [toolCall("asked", "one", 1, { ended_at: null }), toolCall("other", "one", 3, { ended_at: null })];
    const approvals = [approval("ask", 2, { tool_call_id: "asked" })];
    expect(outline(rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls, approvals }), true)).toEqual(["runningTool other", "approval ask"]);
  });

  test("an approval that was allowed goes when its turn is over, and one that was denied stays in place of its call", () => {
    const approvals = [approval("allowed", 1, { answered_at: 1, answer: "yes" }), approval("denied", 2, { answered_at: 1, answer: "no", tool_call_id: "refused" })];
    const toolCalls = [toolCall("refused", "one", 3)];
    const live = rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls, approvals });
    const over = rows({ segments, turns: [turn("one", "only")], toolCalls, approvals });
    expect(outline(live, true)).toEqual(["approval allowed", "approval denied", "working one-end"]);
    expect(outline(over, true)).toEqual(["approval denied"]);
  });
});
