import { expect, test } from "vitest";
import type { MessageRow, SubagentRow, ToolCallRow } from "$lib/messages/rows";
import { childChat } from "$lib/messages/testRows";
import { busyFirst, childStatus, findAnswer, groupByPrompt, laneEntries, laneWork, subagentLine, subagentStatus, subagentTitle, turnLanes } from "./lanes";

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
    ...{ id, change: 1, chat_id: "chat", turn_id: "turn", agent_tool_id: null, parent_subagent_id: null, title: id, kind: null },
    ...{ state: "idle", stop_reason: null, model: null, effort: null, position: null, prompt_start: null, answer_start: null, started_at: 0, ended_at: 1 },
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
    ...{ segments: [], turns: new Map(), approvals: [], questions: [] },
    subagents: [subagent("late", { started_at: 9 }), subagent("early", { started_at: 1 }), subagent("other", { turn_id: "another" })],
    children: [childChat("child", { parent_turn_id: "turn", started_at: 5 }), childChat("stranger", { parent_turn_id: "another" })],
    messages: [message("parent", 1), message("inner", 2, own)],
    toolCalls: [toolCall("call", 3, own), toolCall("parentCall", 4)],
  };
  const lanes = turnLanes("turn", rows);
  expect(lanes.map(lane => lane.id)).toEqual(["early", "child", "late"]);
  expect(lanes.map(lane => (lane.type === "subagent" ? [...lane.work.steps.map(step => step.key), lane.work.answer].filter(Boolean) : []))).toEqual([[], [], ["call", "inner"]]);
});

test("a lane at work comes before every one that is done, and the newest comes first", () => {
  const rows = {
    ...{ segments: [], turns: new Map(), approvals: [], questions: [], messages: [], toolCalls: [] },
    subagents: [subagent("done", { started_at: 1 }), subagent("busy", { state: "running", started_at: 2, ended_at: null }), subagent("later", { started_at: 8 })],
    children: [childChat("busyChild", { parent_turn_id: "turn", status: "running", started_at: 5, ended_at: null })],
  };
  expect(busyFirst(turnLanes("turn", rows)).map(lane => lane.id)).toEqual(["busyChild", "busy", "later", "done"]);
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
  const label = (columns: Partial<SubagentRow>) => subagentStatus(subagent("a", columns), false).label;
  expect([label({}), label({ stop_reason: "end_turn" }), label({ stop_reason: "cancelled" }), label({ state: "running" })]).toEqual(["Done", "Done", "Stopped", "Working"]);
});

test("a lane has the prompt, the steps and, once it is done, the answer", () => {
  const messages = [message("prompt", 1, { role: "user" }), message("start", 2), message("last", 4)];
  const calls = [toolCall("a", 3)];
  const keys = (isDone: boolean) => {
    const { prompt, steps, answer } = laneWork(messages, calls, isDone);
    return [prompt, steps.map(step => step.key), answer];
  };
  expect(keys(true)).toEqual(["prompt", ["start", "a"], "last"]);
  expect(keys(false)).toEqual(["prompt", ["start", "a", "last"], ""]);
  expect(laneWork([], [], true)).toEqual({ prompt: "", steps: [], answer: "", toolCalls: [] });
});

test("a lane's line tells what it does now, then what it answered or did", () => {
  const prompt = message("Count **all** plants.\nThen stop.", 1, { role: "user" });
  const line = (columns: Partial<SubagentRow>, messages: MessageRow[], calls: ToolCallRow[] = []) => {
    const row = subagent("Counter", columns);
    return subagentLine(row, laneWork(messages, calls, row.state !== "running"));
  };
  const running = { state: "running" };
  expect(line(running, [prompt], [toolCall("ls beds", 2, { ended_at: null }), toolCall("ls pots", 3)])).toBe("ls beds");
  expect(line(running, [prompt, message("hm", 4, { role: "thought" })])).toBe("Thinking");
  expect(line({}, [prompt, message("## Result\n\n12 plants", 4)])).toBe("Result");
  expect(line({}, [prompt], [toolCall("a", 2)])).toBe("Read 1 file");
  expect(line({}, [prompt])).toBe("Count all plants.");
  expect(line({ title: null }, [prompt])).toBe("");
});

test("a subagent whose messages are not loaded is named and described by its row", () => {
  const nothing = laneWork([], [], true);
  const row = subagent("a", { title: null, kind: "Explore", prompt_start: "# Count the *plants*\nAll", answer_start: "```\nx\n```\n**12** plants" });
  expect(subagentTitle(row, nothing)).toBe("Count the *plants*");
  expect(subagentLine(row, nothing)).toBe("x");
  expect(subagentLine(subagent("b", { prompt_start: "Count them." }), nothing)).toBe("Count them.");
});

test("a child that has no place yet is queued, until it is cancelled", () => {
  const child = { ...childChat("child", { status: "running", ended_at: null }), queue_held_reason: "no_place" as const };
  expect(childStatus(child).label).toBe("Queued");
  expect(childStatus({ ...child, child: { ...child.child, status: "cancelled" } }).label).toBe("Cancelled");
});
