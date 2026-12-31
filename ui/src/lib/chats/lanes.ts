import type { ChatRows } from "$lib/data/rowStore";
import type { Agent, ChildChat, MessageRow, SubagentRow, ToolCallRow } from "$lib/messages/rows";
import { messageItems, type MessageItem } from "./messageItems";
import { summariseToolCalls } from "./toolSummary";

/** One thing in an open lane: a message, or calls with no message between them. */
export type LaneEntry = MessageItem | { type: "calls"; key: string; toolCalls: ToolCallRow[] };

/** What a subagent or a child was asked, what it did and what it answered. Text that an agent doesn't send is empty. */
export interface LaneWork {
  prompt: string;
  steps: LaneEntry[];
  /** Empty until it is done. What it wrote before then is one of the steps. */
  answer: string;
  toolCalls: ToolCallRow[];
}

/** The work of one subagent. A child is a whole chat, which is loaded when its lane is opened. */
export type Lane =
  { type: "subagent"; id: string; agent: Agent | null; subagent: SubagentRow; work: LaneWork; isWaiting: boolean } | { type: "child"; id: string; agent: Agent | null; chat: ChildChat };

export type LaneTone = "working" | "waiting" | "failed" | "over";

export interface LaneStatus {
  label: string;
  tone: LaneTone;
  startedAt: number;
  /** Null while it still works, or waits. */
  endedAt: number | null;
}

/** Messages and calls in the order they came, with calls that follow each other together. */
export function laneEntries(messages: MessageRow[], toolCalls: ToolCallRow[]): LaneEntry[] {
  const rows = [...messages.map(message => ({ position: message.position, message })), ...toolCalls.map(toolCall => ({ position: toolCall.position, toolCall }))];
  rows.sort((first, second) => first.position - second.position);
  const entries: LaneEntry[] = [];
  let run: MessageRow[] = [];
  const endRun = () => {
    entries.push(...messageItems(run));
    run = [];
  };
  for (const row of rows) {
    if ("message" in row) {
      run.push(row.message);
      continue;
    }
    endRun();
    const last = entries.at(-1);
    if (last?.type === "calls") last.toolCalls.push(row.toolCall);
    else entries.push({ type: "calls", key: row.toolCall.id, toolCalls: [row.toolCall] });
  }
  endRun();
  return entries;
}

export function laneWork(messages: MessageRow[], toolCalls: ToolCallRow[], isDone: boolean): LaneWork {
  const inOrder = messages.toSorted((first, second) => first.position - second.position);
  const prompt = inOrder[0]?.role === "user" ? inOrder[0] : undefined;
  const last = inOrder.at(-1);
  const answer = isDone && last?.role === "agent" ? last : undefined;
  const others = inOrder.filter(message => message !== prompt && message !== answer);
  return { prompt: prompt?.text ?? "", steps: laneEntries(others, toolCalls), answer: answer?.text ?? "", toolCalls };
}

type LaneRows = Pick<ChatRows, "subagents" | "children" | "messages" | "toolCalls" | "turns" | "segments" | "approvals" | "questions">;

/** A lane for each subagent and each child chat, oldest first. A subagent runs in the agent of its turn. */
export function chatLanes({ subagents, children, messages, toolCalls, turns, segments, approvals, questions }: LaneRows): Lane[] {
  const askingCallIDs = new Set([...approvals, ...questions].filter(request => request.answered_at === null).map(request => request.tool_call_id));
  const lanes = [
    ...subagents.map((subagent): Lane => {
      const isOwn = (row: { subagent_id: string | null }) => row.subagent_id === subagent.id;
      const work = laneWork(messages.filter(isOwn), toolCalls.filter(isOwn), subagent.state !== "running");
      const segmentID = turns.get(subagent.turn_id)?.segment_id;
      const isWaiting = subagent.state === "running" && work.toolCalls.some(toolCall => askingCallIDs.has(toolCall.id));
      return { type: "subagent", id: subagent.id, agent: segments.find(segment => segment.id === segmentID)?.agent ?? null, subagent, work, isWaiting };
    }),
    ...children.map((chat): Lane => ({ type: "child", id: chat.id, agent: chat.agent, chat })),
  ];
  return lanes.sort((first, second) => laneStatus(first).startedAt - laneStatus(second).startedAt);
}

/** Those at work first, then the others. In both, the newest is first. */
export function busyFirst(lanes: Lane[]): Lane[] {
  const byStart = lanes.toSorted((first, second) => laneStatus(second).startedAt - laneStatus(first).startedAt);
  const isBusy = (lane: Lane) => laneStatus(lane).endedAt === null;
  return [...byStart.filter(isBusy), ...byStart.filter(lane => !isBusy(lane))];
}

/** The lanes that one turn started. */
export function turnLanes(turnID: string, rows: LaneRows): Lane[] {
  return chatLanes({
    ...rows,
    subagents: rows.subagents.filter(subagent => subagent.turn_id === turnID),
    children: rows.children.filter(chat => chat.child.parent_turn_id === turnID),
  });
}

/** The children of one turn that were given the same prompt, so their answers can be compared. A child with a prompt of its own is in no group. */
export function groupByPrompt(children: ChildChat[]): ChildChat[][] {
  const groups = Map.groupBy(children, chat => `${chat.child.parent_turn_id} ${chat.child.prompt.trim()}`);
  return [...groups.values()].filter(group => group.length > 1);
}

/** The answer to what the parent asked: the last reply of the child's first turn. What was asked in the child later is not part of it. */
export function findAnswer({ messages }: Pick<ChatRows, "messages">): MessageRow | undefined {
  return messages.findLast(message => message.turn_id === messages[0].turn_id && message.role === "agent" && message.subagent_id === null);
}

/** The first line of a text that says something, without the marks of Markdown. */
export function plainLine(text: string): string {
  const lines = text.split("\n").filter(line => !line.trimStart().startsWith("```"));
  const plain = lines.map(line =>
    line
      .replace(/^\s*(#+|>|[-*+]|\d+\.)\s+/, "")
      .replace(/\*\*|__|`/g, "")
      .trim()
  );
  return plain.find(line => /[\p{L}\p{N}]/u.test(line)) ?? "";
}

/** An agent may give its subagent no title. What it was asked says more than its kind then. */
export function subagentTitle({ title, kind, prompt_start }: SubagentRow, { prompt }: LaneWork): string {
  return title || plainLine(prompt || (prompt_start ?? "")) || kind || "Subagent";
}

/**
 * One line on what a subagent does now, or on what came of it. Empty when its agent tells nothing more than its title. The row says how the
 * prompt and the answer start, for a subagent whose messages are not loaded.
 */
export function subagentLine({ state, title, prompt_start, answer_start }: SubagentRow, { prompt, steps, answer, toolCalls }: LaneWork): string {
  const result = answer || answer_start;
  if (result) return plainLine(result);
  const last = steps.at(-1);
  if (state === "running" && last) {
    if (last.type === "calls") return (last.toolCalls.findLast(call => call.ended_at === null) ?? last.toolCalls[last.toolCalls.length - 1]).title;
    return last.type === "reply" ? plainLine(last.text) : "Thinking";
  }
  if (toolCalls.length > 0) return summariseToolCalls(toolCalls).join(", ");
  return title ? plainLine(prompt || (prompt_start ?? "")) : "";
}

const working = { label: "Working", tone: "working" } as const;
const waiting = { label: "Waiting", tone: "waiting" } as const;
const queued = { label: "Queued", tone: "over" } as const;

export function subagentStatus({ state, stop_reason, started_at, ended_at }: SubagentRow, isWaiting: boolean): LaneStatus {
  if (state === "running") return { ...(isWaiting ? waiting : working), startedAt: started_at, endedAt: null };
  const isDone = stop_reason === null || stop_reason === "end_turn";
  return { label: isDone ? "Done" : "Stopped", tone: "over", startedAt: started_at, endedAt: ended_at };
}

const childStatuses = {
  running: working,
  ended: { label: "Done", tone: "over" },
  failed: { label: "Failed", tone: "failed" },
  cancelled: { label: "Cancelled", tone: "over" },
  cut_short: { label: "Cut short", tone: "over" },
} as const;

export function childStatus({ state, child, queue_held_reason }: ChildChat): LaneStatus {
  const isQueued = child.status === "running" && queue_held_reason === "no_place";
  if (isQueued) return { ...queued, startedAt: child.started_at, endedAt: null };
  const isWaiting = child.status === "running" && (state === "approval" || state === "question");
  return { ...(isWaiting ? waiting : childStatuses[child.status]), startedAt: child.started_at, endedAt: child.ended_at };
}

export function laneStatus(lane: Lane): LaneStatus {
  return lane.type === "subagent" ? subagentStatus(lane.subagent, lane.isWaiting) : childStatus(lane.chat);
}
