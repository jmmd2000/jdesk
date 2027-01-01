import { describe, expect, test } from "vitest";
import type { ChatRows } from "$lib/data/rowStore";
import type { Agent, ApprovalRow, MessageRow, SegmentRow, SubagentRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { childChat } from "$lib/messages/testRows";
import { buildThread } from "./thread";

function segment(id: string, position: number, agent: Agent, columns: Partial<SegmentRow> = {}): SegmentRow {
  return {
    id,
    change: 1,
    chat_id: "chat",
    position,
    agent,
    source: "live",
    fork_of: null,
    read_short: false,
    messages_only: false,
    hidden: false,
    options: null,
    commands: null,
    started_at: 0,
    ...columns,
  };
}

function turn(id: string, segmentID: string, columns: Partial<TurnRow> = {}): TurnRow {
  return { id, change: 1, segment_id: segmentID, position: 0, kind: "prompt", status: "ended", stalled: false, error: null, started_at: 0, ...columns };
}

function message(id: string, turnID: string, position: number, columns: Partial<MessageRow> = {}): MessageRow {
  return { id, change: 1, turn_id: turnID, chat_id: "chat", position, role: "agent", subagent_id: null, text: id, attachments: [], final: true, ...columns };
}

function toolCall(id: string, turnID: string, position: number, columns: Partial<ToolCallRow> = {}): ToolCallRow {
  return {
    ...{ id, change: 1, turn_id: turnID, chat_id: "chat", position, agent_tool_id: `agent-${id}`, subagent_id: null, subagent_title: null, kind: "read", title: id, status: "completed" },
    ...{ locations: [], diffs: [], long_running: false, started_at: 0, ended_at: 1 },
    ...columns,
  };
}

function subagent(id: string, columns: Partial<SubagentRow> = {}): SubagentRow {
  return {
    ...{ id, change: 1, chat_id: "chat", turn_id: "one", agent_tool_id: null, parent_subagent_id: null, title: id, kind: null },
    ...{ state: "idle", stop_reason: null, model: null, effort: null, position: null, prompt_start: null, answer_start: null, started_at: 0, ended_at: 1 },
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
    ...{ kind: "execute", title: id, command: null, locations: [], options, answer: null, extra: {} },
    ...columns,
  };
}

function rows({ turns, ...parts }: Partial<Omit<ChatRows, "turns">> & { segments: SegmentRow[]; turns: TurnRow[] }): ChatRows {
  const none = { messages: [], toolCalls: [], subagents: [], children: [], approvals: [], questions: [], artefacts: [] };
  return { ...none, ...parts, turns: new Map(turns.map(row => [row.id, row])) };
}

function outline(chatRows: ChatRows, hasOlder = false): string[] {
  return buildThread(chatRows, hasOlder).map(item => `${item.type} ${item.key}`);
}

test("the answer to a question is on the line of its question, and is not drawn again as a message", () => {
  const turns = [turn("one", "first"), turn("two", "first", { kind: "answer" })];
  const messages = [message("a", "one", 1), message("sent", "two", 2, { role: "user" }), message("b", "two", 3)];
  expect(outline(rows({ segments: [segment("first", 0, "antigravity")], turns, messages }))).toEqual(["segment first", "reply a", "reply b"]);
});

describe("the segment line", () => {
  const segments = [segment("first", 0, "claude"), segment("second", 1, "claude"), segment("third", 2, "codex")];
  const turns = [turn("one", "first"), turn("two", "second"), turn("three", "third")];
  const messages = [message("a", "one", 1), message("b", "two", 2), message("c", "three", 3)];

  test("shows where the chat starts and where another agent takes over", () => {
    expect(outline(rows({ segments, turns, messages }))).toEqual(["segment first", "reply a", "reply b", "segment third", "reply c"]);
  });

  test("shows at the end as soon as the chat is handed over, and goes when it is handed back before a message", () => {
    const handedOver = { segments: segments.slice(1), turns: [turns[1]], messages: [messages[1]] };
    expect(outline(rows(handedOver))).toEqual(["segment second", "reply b", "segment third"]);
    const handedBack = { ...handedOver, segments: [...handedOver.segments, segment("fourth", 3, "claude")] };
    expect(outline(rows(handedBack))).toEqual(["segment second", "reply b"]);
    const carriedOn = { ...handedBack, turns: [turns[1], turn("four", "fourth")], messages: [messages[1], message("d", "four", 4)] };
    expect(outline(rows(carriedOn))).toEqual(["segment second", "reply b", "reply d"]);
  });

  test("shows where jdesk continues a chat from outside in the same agent, and where its history starts part-way", () => {
    const outside = [segment("first", 0, "claude", { source: "read", read_short: true }), segment("second", 1, "claude", { fork_of: "session" }), segment("third", 2, "claude")];
    const items = buildThread(rows({ segments: outside, turns, messages }), false);
    expect(items.map(item => (item.type === "segment" ? `${item.key} ${item.start}` : item.key))).toEqual(["first outside", "first-shortened", "a", "second copied", "b", "c"]);
  });

  test("a chat from outside that goes on in its own session has no line where jdesk or the other program takes its turn", () => {
    const shared = [segment("first", 0, "claude", { source: "read" }), segment("second", 1, "claude"), segment("third", 2, "claude", { source: "read" })];
    expect(outline(rows({ segments: shared, turns, messages }))).toEqual(["segment first", "reply a", "reply b", "reply c"]);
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
    row: { id: "art", change: 1, chat_id: "chat", path: "flow.html", kind: "html" as const, scripts_allowed: false, answers: null, sent_answers: null, created_at: 0 },
    versions: [version(1, "one"), version(2, "one"), version(3, null), version(4, "two")],
  };
  const turns = [turn("one", "only"), turn("two", "only")];
  const chatRows = { ...rows({ segments: [segment("only", 1, "codex")], turns, messages: [message("a", "one", 1), message("b", "two", 2)] }), artefacts: [artefact] };
  const lines = buildThread(chatRows, true).map(item => (item.type === "artefact" ? `version ${item.version.position}` : item.key));
  expect(lines).toEqual(["a", "version 2", "b", "version 4"]);
});

describe("a turn", () => {
  const segments = [segment("only", 1, "codex")];

  test("thoughts come before the reply that follows them, each run as one", () => {
    const messages = [message("t1", "one", 1, { role: "thought" }), message("t2", "one", 2, { role: "thought" }), message("a", "one", 3), message("t3", "one", 4, { role: "thought" })];
    const items = buildThread(rows({ segments, turns: [turn("one", "only")], messages }), true);
    expect(items).toEqual([
      { type: "thoughts", key: "t1", thoughts: ["t1", "t2"] },
      { type: "reply", key: "a", text: "a", isFinished: true },
      { type: "thoughts", key: "t3", thoughts: ["t3"] },
    ]);
  });

  test("a call with no end is running only while its turn is", () => {
    const toolCalls = [toolCall("done", "one", 1), toolCall("open", "one", 2, { ended_at: null })];
    const live = rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls });
    const cut = rows({ segments, turns: [turn("one", "only", { status: "cut_short" })], toolCalls });
    expect(outline(live, true)).toEqual(["tools done-tools", "runningTool open"]);
    expect(outline(cut, true)).toEqual(["tools done-tools", "ending one-end"]);
  });

  test("a turn is drawn in the order it happened, with the calls between two texts as one group", () => {
    const messages = [message("t1", "one", 1, { role: "thought" }), message("t2", "one", 3, { role: "thought" }), message("a", "one", 5), message("b", "one", 8)];
    const toolCalls = [toolCall("x", "one", 2), toolCall("y", "one", 4), toolCall("z", "one", 6), toolCall("refused", "one", 7)];
    const approvals = [approval("denied", 7, { answered_at: 1, answer: "no", tool_call_id: "refused" })];
    const items = buildThread(rows({ segments, turns: [turn("one", "only")], messages, toolCalls, approvals }), true);
    expect(items.map(item => item.key)).toEqual(["t1", "x-tools", "a", "z-tools", "denied", "b"]);
    expect(items[1]).toMatchObject({ toolCalls: [{ id: "x" }, { id: "y" }] });
  });

  test("a subagent's messages and calls are in its lane, and so is the call that started it", () => {
    const messages = [message("a", "one", 1), message("inner", "one", 3, { subagent_id: "helper" })];
    const toolCalls = [toolCall("start", "one", 2), toolCall("x", "one", 4, { subagent_id: "helper" }), toolCall("y", "one", 5)];
    const items = buildThread(rows({ segments, turns: [turn("one", "only")], messages, toolCalls, subagents: [subagent("helper", { agent_tool_id: "agent-start" })] }), true);
    expect(items.map(item => item.key)).toEqual(["a", "one-lanes", "y-tools"]);
    expect(items[2]).toMatchObject({ toolCalls: [{ id: "y" }] });
    expect(items[1]).toMatchObject({ lanes: [{ id: "helper", work: { steps: [{ key: "x" }], answer: "inner" } }] });
  });

  test("what a subagent does after its turn has ended is in its lane too", () => {
    const late = { subagent_id: "helper" };
    const parts = {
      segments: [segment("only", 1, "claude")],
      turns: [turn("one", "only"), turn("two", "only", { kind: "late" })],
      messages: [message("a", "one", 1), message("answer", "two", 4, late), message("b", "two", 5)],
      toolCalls: [toolCall("x", "one", 2, late), toolCall("y", "two", 3, late)],
      subagents: [subagent("helper")],
    };
    const items = buildThread(rows(parts), true).filter(item => item.type !== "segment");
    expect(items.map(item => item.type)).toEqual(["reply", "lanes", "reply"]);
    expect(items[1]).toMatchObject({ lanes: [{ work: { answer: "answer", toolCalls: [{ id: "x" }, { id: "y" }] } }] });
  });

  test("a subagent that is done doesn't stand for the work of a turn that still runs", () => {
    const parts = { segments, turns: [turn("one", "only", { status: "running" })], messages: [message("a", "one", 1)] };
    expect(outline(rows({ ...parts, subagents: [subagent("helper")] }), true)).toEqual(["reply a", "lanes one-lanes", "working one-end"]);
    const active = rows({ ...parts, subagents: [subagent("helper", { state: "running", ended_at: null })] });
    expect(buildThread(active, true).at(-1)).toMatchObject({ type: "working", key: "one-end", status: "lanesWorking" });
  });

  test("what a child asks shows in the turn that started it, also when that turn is over", () => {
    const child = childChat("child", { parent_turn_id: "one" });
    const approvals = [approval("own", 2, { answered_at: 1, answer: "yes" }), approval("asked", 9, { chat_id: "child", turn_id: "elsewhere", asked_at: 5 })];
    const parts = { segments, messages: [message("a", "one", 1), message("b", "two", 3)], children: [child], approvals };
    expect(outline(rows({ ...parts, turns: [turn("one", "only"), turn("two", "only")] }), true)).toEqual(["reply a", "lanes one-lanes", "approval asked", "reply b"]);
  });

  test("a turn in which the agent wrote a summary shows what it wrote and not what it was asked", () => {
    const messages = [message("asked", "one", 1, { role: "user" }), message("written", "one", 2)];
    expect(outline(rows({ segments, messages, turns: [turn("one", "only", { kind: "summary" })] }), true)).toEqual(["reply written"]);
  });

  test("an approval that waits stands in for its call, at the end of the turn", () => {
    const toolCalls = [toolCall("asked", "one", 1, { ended_at: null }), toolCall("other", "one", 3, { ended_at: null })];
    const approvals = [approval("ask", 2, { tool_call_id: "asked" })];
    expect(outline(rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls, approvals }), true)).toEqual(["runningTool other", "approval ask"]);
  });

  test("a question that waits stands in for its call", () => {
    const toolCalls = [toolCall("asking", "one", 1, { ended_at: null })];
    const row = {
      ...{ id: "which", change: 1, turn_id: "one", chat_id: "chat", position: 2, tool_call_id: "asking", subagent_title: null },
      ...{ asked_at: 0, answered_at: null, message: "Which?", options: {}, answer: null },
    };
    expect(outline(rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls, questions: [row] }), true)).toEqual(["question which"]);
  });

  test("an approval that was allowed goes when its turn is over, and one that was denied stays in place of its call", () => {
    const approvals = [approval("allowed", 1, { answered_at: 1, answer: "yes" }), approval("denied", 2, { answered_at: 1, answer: "no", tool_call_id: "refused" })];
    const toolCalls = [toolCall("refused", "one", 3)];
    const live = rows({ segments, turns: [turn("one", "only", { status: "running" })], toolCalls, approvals });
    const over = rows({ segments, turns: [turn("one", "only")], toolCalls, approvals });
    expect(outline(live, true)).toEqual(["approval allowed", "approval denied", "working one-end"]);
    expect(outline(over, true)).toEqual(["approval denied"]);
  });

  test("an approval that the helper allowed by itself is never there", () => {
    const approvals = [approval("own", 1, { answered_at: 1, answer: "yes", extra: { allowed_by: "jdesk" } })];
    expect(outline(rows({ segments, turns: [turn("one", "only", { status: "running" })], approvals }), true)).toEqual(["working one-end"]);
  });
});
