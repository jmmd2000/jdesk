import type { ChatRows } from "$lib/data/rowStore";
import type { ChildChat, MessageRow, SubagentRow, ToolCallRow } from "$lib/messages/rows";
import { messageItems, type MessageItem } from "./messageItems";

/** One thing in an open lane: a message, or calls with no message between them. */
export type LaneEntry = MessageItem | { type: "calls"; key: string; toolCalls: ToolCallRow[] };

/** The work of one subagent. A child is a whole chat, which is loaded when its lane is opened. */
export type Lane = { type: "subagent"; id: string; subagent: SubagentRow; entries: LaneEntry[] } | { type: "child"; id: string; chat: ChildChat };

export interface LaneStatus {
  label: string;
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

function laneStart(lane: Lane): number {
  return lane.type === "subagent" ? lane.subagent.started_at : lane.chat.child.started_at;
}

/** A lane for each subagent and each child chat that a turn started, oldest first. */
export function turnLanes(turnID: string, { subagents, children, messages, toolCalls }: Pick<ChatRows, "subagents" | "children" | "messages" | "toolCalls">): Lane[] {
  const subagentLanes = subagents
    .filter(subagent => subagent.turn_id === turnID)
    .map((subagent): Lane => {
      const isOwn = (row: { subagent_id: string | null }) => row.subagent_id === subagent.id;
      return { type: "subagent", id: subagent.id, subagent, entries: laneEntries(messages.filter(isOwn), toolCalls.filter(isOwn)) };
    });
  const childLanes = children.filter(chat => chat.child.parent_turn_id === turnID).map((chat): Lane => ({ type: "child", id: chat.id, chat }));
  return [...subagentLanes, ...childLanes].sort((first, second) => laneStart(first) - laneStart(second));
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

/** An agent may give its subagent no title. */
export function subagentTitle({ title, kind }: SubagentRow): string {
  return title ?? kind ?? "Subagent";
}

export function subagentStatus({ state, stop_reason, started_at, ended_at }: SubagentRow): LaneStatus {
  if (state === "running") return { label: "Working", startedAt: started_at, endedAt: null };
  const isDone = stop_reason === null || stop_reason === "end_turn";
  return { label: isDone ? "Done" : "Stopped", startedAt: started_at, endedAt: ended_at };
}

const childLabels = { running: "Working", ended: "Done", failed: "Failed", cancelled: "Cancelled", cut_short: "Cut short" };

export function childStatus({ state, child }: ChildChat): LaneStatus {
  const isWaiting = child.status === "running" && (state === "approval" || state === "question");
  return { label: isWaiting ? "Waiting" : childLabels[child.status], startedAt: child.started_at, endedAt: child.ended_at };
}

export function laneStatus(lane: Lane): LaneStatus {
  return lane.type === "subagent" ? subagentStatus(lane.subagent) : childStatus(lane.chat);
}
