import type { ChatRows } from "$lib/data/rowStore";
import type { Agent, MessageRow, SegmentRow, ToolCallRow, TurnRow } from "$lib/messages/rows";

/** One thing the thread draws. `key` stays the same while the thing grows. */
export type ThreadItem =
  | { type: "segment"; key: string; agent: Agent; isContinued: boolean; startedAt: number }
  | { type: "prompt"; key: string; text: string }
  | { type: "handover"; key: string; text: string }
  | { type: "reply"; key: string; text: string; thoughts: string[] }
  /** Thinking with no reply after it yet. */
  | { type: "thoughts"; key: string; thoughts: string[] }
  | { type: "tools"; key: string; toolCalls: ToolCallRow[]; subagentCount: number }
  | { type: "runningTool"; key: string; toolCall: ToolCallRow }
  | { type: "working"; key: string; startedAt: number; status: "working" | "stalled" | "stopping" }
  | { type: "ending"; key: string; status: "cancelled" | "cut_short" | "failed"; error: string | null };

/** The rows of one turn that are loaded. A turn cut by the edge of a page has only its later ones. */
interface LoadedTurn {
  id: string;
  turn: TurnRow | undefined;
  position: number;
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
}

function collectTurns({ turns, messages, toolCalls }: ChatRows): LoadedTurn[] {
  const loaded = new Map<string, LoadedTurn>();
  const find = (row: { turn_id: string; position: number }): LoadedTurn => {
    const found = loaded.get(row.turn_id) ?? { id: row.turn_id, turn: turns.get(row.turn_id), position: row.position, messages: [], toolCalls: [] };
    found.position = Math.min(found.position, row.position);
    loaded.set(row.turn_id, found);
    return found;
  };
  for (const message of messages) find(message).messages.push(message);
  for (const toolCall of toolCalls) find(toolCall).toolCalls.push(toolCall);
  return [...loaded.values()].sort((first, second) => first.position - second.position);
}

/** Prompts and replies in order, with each run of thoughts under the reply that follows it. */
function messageItems(messages: MessageRow[]): ThreadItem[] {
  const items: ThreadItem[] = [];
  let thoughts: MessageRow[] = [];
  for (const message of messages) {
    switch (message.role) {
      case "thought":
        thoughts.push(message);
        break;
      case "user":
        items.push({ type: "prompt", key: message.id, text: message.text });
        break;
      case "handover":
        items.push({ type: "handover", key: message.id, text: message.text });
        break;
      case "agent":
        items.push({ type: "reply", key: message.id, text: message.text, thoughts: thoughts.map(thought => thought.text) });
        thoughts = [];
        break;
    }
  }
  if (thoughts.length > 0) items.push({ type: "thoughts", key: thoughts[0].id, thoughts: thoughts.map(thought => thought.text) });
  return items;
}

function isRunning(toolCall: ToolCallRow): boolean {
  return toolCall.ended_at === null;
}

/** What a running turn says about itself. A call in progress has its own clock, so nothing more is said. */
function runningStatus(turn: TurnRow, hasRunningCall: boolean, isStopping: boolean): ThreadItem[] {
  const item = { type: "working", key: `${turn.id}-end`, startedAt: turn.started_at } as const;
  if (isStopping) return [{ ...item, status: "stopping" }];
  if (turn.stalled) return [{ ...item, status: "stalled" }];
  return hasRunningCall ? [] : [{ ...item, status: "working" }];
}

function turnItems({ id, turn, messages, toolCalls }: LoadedTurn, isStopping: boolean): ThreadItem[] {
  // A subagent's own messages and calls are counted, not drawn.
  const items = messageItems(messages.filter(message => message.subagent_id === null));
  const ownCalls = toolCalls.filter(toolCall => toolCall.subagent_id === null);
  const subagentCount = new Set([...messages, ...toolCalls].flatMap(row => row.subagent_id ?? [])).size;

  const isLive = turn?.status === "running";
  const running = isLive ? ownCalls.filter(isRunning) : [];
  const finished = ownCalls.filter(toolCall => !running.includes(toolCall));
  if (finished.length > 0 || subagentCount > 0) items.push({ type: "tools", key: `${id}-tools`, toolCalls: finished, subagentCount });
  for (const toolCall of running) items.push({ type: "runningTool", key: toolCall.id, toolCall });

  if (!turn || turn.status === "ended") return items;
  if (turn.status === "running") items.push(...runningStatus(turn, running.length > 0, isStopping));
  else items.push({ type: "ending", key: `${id}-end`, status: turn.status, error: turn.error });
  return items;
}

/** The line where another agent takes over, or where the chat starts. */
function segmentItem(segment: SegmentRow, segments: SegmentRow[]): ThreadItem[] {
  const previous = segments[segments.indexOf(segment) - 1];
  if (previous?.agent === segment.agent) return [];
  return [{ type: "segment", key: segment.id, agent: segment.agent, isContinued: previous !== undefined, startedAt: segment.started_at }];
}

/**
 * Turns a chat's rows into what the thread draws, oldest first. `hasOlder` is true while older rows are not loaded. The line of
 * the oldest segment then waits, because the segment may start further up. `isStopping` is true from the click on
 * Stop until the turn has ended.
 */
export function buildThread(rows: ChatRows, hasOlder: boolean, isStopping = false): ThreadItem[] {
  const segments = rows.segments.filter(segment => !segment.hidden);
  const hiddenIDs = new Set(rows.segments.filter(segment => segment.hidden).map(segment => segment.id));
  const items: ThreadItem[] = [];
  let currentSegmentID: string | undefined;
  collectTurns(rows).forEach((loaded, index) => {
    const segmentID = loaded.turn?.segment_id;
    if (segmentID !== undefined && hiddenIDs.has(segmentID)) return;
    const segment = segments.find(candidate => candidate.id === segmentID);
    if (segment && segment.id !== currentSegmentID) {
      currentSegmentID = segment.id;
      const mayStartFurtherUp = hasOlder && index === 0;
      if (!mayStartFurtherUp) items.push(...segmentItem(segment, segments));
    }
    items.push(...turnItems(loaded, isStopping));
  });
  return items;
}
