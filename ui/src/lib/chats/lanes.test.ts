import { expect, test } from "vitest";
import type { MessageRow, SubagentRow, ToolCallRow } from "$lib/messages/rows";
import { childChat } from "$lib/messages/testRows";
import { findAnswer, groupByPrompt, laneEntries, subagentStatus, turnLanes } from "./lanes";

function message(id: string, position: number, columns: Partial<MessageRow> = {}): MessageRow {
  return { id, change: 1, turn_id: "turn", chat_id: "chat", position, role: "agent", subagent_id: null, text: id, attachments: [], final: true, ...columns };
}

function toolCall(id: string, position: number, columns: Partial<ToolCallRow> = {}): ToolCallRow {
  return {
    ...{ id, change: 1, turn_id: "turn", chat_id: "chat", position, agent_tool_id: `agent-${id}`, subagent_id: null, subagent_title: null, kind: "read", title: id, status: "completed" },
    ...{ locations: [], diffs: [], long_running: false, started_at: 0, ended_at: 1 },
    ...columns,
  };
}

function subagent(id: string, columns: Partial<SubagentRow> = {}): SubagentRow {
  return {
    ...{ id, change: 1, chat_id: "chat", turn_id: "turn", agent_tool_id: null, title: id, kind: null },
    ...{ state: "idle", stop_reason: null, recent: [], position: null, started_at: 0, ended_at: 1 },
    ...columns,
  };
}

test("messages and calls keep their order, and calls that follow each other are together", () => {
  const messages = [message("prompt", 1, { role: "user" }), message("thought", 2, { role: "thought" }), message("first", 5), message("last", 7)];
  const entries = laneEntries(messages, [toolCall("c", 6), toolCall("a", 3), toolCall("b", 4)]);
  expect(entries.map(entry => (entry.type === "calls" ? entry.toolCalls.map(call => call.id) : entry.key))).toEqual(["prompt", "thought", ["a", "b"], "first", ["c"], "last"]);
});

test("each row goes to the lane of its own subagent, in the turn that started it", () => {
  const own = { subagent_id: "late" };
  const rows = {
    subagents: [subagent("late", { started_at: 9 }), subagent("early", { started_at: 1 }), subagent("other", { turn_id: "another" })],
    children: [childChat("child", { parent_turn_id: "turn", started_at: 5 }), childChat("stranger", { parent_turn_id: "another" })],
    messages: [message("parent", 1), message("inner", 2, own)],
    toolCalls: [toolCall("call", 3, own), toolCall("parentCall", 4)],
  };
  const lanes = turnLanes("turn", rows);
  expect(lanes.map(lane => lane.id)).toEqual(["early", "child", "late"]);
  expect(lanes.map(lane => (lane.type === "subagent" ? lane.entries.map(entry => entry.key) : []))).toEqual([[], [], ["inner", "call"]]);
});

test("children are compared only when they have the same prompt from the same turn", () => {
  const children = [childChat("a"), childChat("b", { prompt: "How deep?" }), childChat("c", { prompt: "How far?\n" }), childChat("d", { parent_turn_id: "later" }), childChat("e")];
  expect(groupByPrompt(children).map(group => group.map(chat => chat.id))).toEqual([["a", "c", "e"]]);
  expect(groupByPrompt(children.slice(0, 2))).toEqual([]);
});

test("the answer is the last reply of the child's first turn, whatever was asked later", () => {
  const messages = [message("prompt", 1, { role: "user" }), message("start", 2), message("answer", 3), message("inner", 4, { subagent_id: "helper" }), message("later", 5, { turn_id: "second" })];
  expect(findAnswer({ messages })?.id).toBe("answer");
  expect(findAnswer({ messages: messages.slice(0, 1) })).toBeUndefined();
  expect(findAnswer({ messages: [] })).toBeUndefined();
});

test("an idle subagent is done unless the agent gives another reason", () => {
  const label = (columns: Partial<SubagentRow>) => subagentStatus(subagent("a", columns)).label;
  expect([label({}), label({ stop_reason: "end_turn" }), label({ stop_reason: "cancelled" }), label({ state: "running" })]).toEqual(["Done", "Done", "Stopped", "Working"]);
});
