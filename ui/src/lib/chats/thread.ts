import type { Artefact, ChatRows } from "$lib/data/rowStore";
import type { Agent, ApprovalRow, ArtefactVersionRow, ChildChat, MessageRow, QuestionRow, SegmentRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { approvalOutcome } from "./approvals";
import { findArtefactWrites, type ArtefactWrites } from "./artefactWrites";
import { groupByPrompt, laneStatus, turnLanes, type Lane } from "./lanes";
import { messageItems, type MessageItem } from "./messageItems";

/**
 * How a segment came to be:
 * - `new`: jdesk started the chat with it.
 * - `outside`: another program did, and jdesk shows a copy.
 * - `copied`: jdesk continues what was started outside.
 * - `handed_over`: another agent takes over.
 */
export type SegmentStart = "new" | "outside" | "copied" | "handed_over";

/** One thing the thread draws. `key` stays the same while the thing grows. */
export type ThreadItem =
  /** `before` is the agent that handed over. */
  | { type: "segment"; key: string; agent: Agent; before: Agent | null; start: SegmentStart; startedAt: number }
  /** The history of the segment above starts part-way. */
  | { type: "shortened"; key: string }
  | MessageItem
  | { type: "tools"; key: string; toolCalls: ToolCallRow[]; writes: ArtefactWrites }
  /** The subagents and child chats of the turn. `comparisons` are the children that share a prompt, and `reply` is what the agent itself wrote last. */
  | { type: "lanes"; key: string; turn: TurnRow | undefined; reply: string; lanes: Lane[]; comparisons: ChildChat[][] }
  /** An artefact that the turn made or changed, at the last version it left. */
  | { type: "artefact"; key: string; artefact: Artefact; version: ArtefactVersionRow }
  | { type: "runningTool"; key: string; toolCall: ToolCallRow; writes: ArtefactWrites }
  | { type: "approval"; key: string; approval: ApprovalRow }
  | { type: "question"; key: string; question: QuestionRow }
  | { type: "working"; key: string; startedAt: number; status: "working" | "stalled" | "stopping" | "lanesWorking" }
  | { type: "ending"; key: string; status: "cancelled" | "cut_short" | "failed"; error: string | null };

/** The rows of one turn that are loaded. A turn cut by the edge of a page has only its later ones. */
interface LoadedTurn {
  id: string;
  turn: TurnRow | undefined;
  position: number;
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
  approvals: ApprovalRow[];
  questions: QuestionRow[];
}

/** What a child chat asks goes to the turn that started the child. */
function collectTurns({ turns, messages, toolCalls, children, approvals, questions }: ChatRows): LoadedTurn[] {
  const loaded = new Map<string, LoadedTurn>();
  const find = (row: { turn_id: string; position: number }): LoadedTurn => {
    const found = loaded.get(row.turn_id) ?? {
      ...{ id: row.turn_id, turn: turns.get(row.turn_id), position: row.position },
      ...{ messages: [], toolCalls: [], approvals: [], questions: [] },
    };
    found.position = Math.min(found.position, row.position);
    loaded.set(row.turn_id, found);
    return found;
  };
  for (const message of messages) find(message).messages.push(message);
  for (const toolCall of toolCalls) find(toolCall).toolCalls.push(toolCall);
  const parentTurnIDs = new Map(children.map(chat => [chat.id, chat.child.parent_turn_id]));
  const findAsking = (row: { chat_id: string; turn_id: string; position: number }): LoadedTurn | undefined => {
    const parentTurnID = parentTurnIDs.get(row.chat_id);
    return parentTurnID === undefined ? find(row) : loaded.get(parentTurnID);
  };
  for (const approval of approvals) findAsking(approval)?.approvals.push(approval);
  for (const question of questions) findAsking(question)?.questions.push(question);
  return [...loaded.values()].sort((first, second) => first.position - second.position);
}

function isRunning(toolCall: ToolCallRow): boolean {
  return toolCall.ended_at === null;
}

/**
 * Approvals and questions in order. Once the turn is over, an approval that was allowed is left out, because its call is with
 * the others. So is a request that the end of the turn cancelled. One that the helper allowed by itself is never there. A subagent can outlive the turn, so one that still waits stays.
 */
function requestItems({ turn, approvals, questions }: LoadedTurn, keptIDs: ReadonlySet<string>): ThreadItem[] {
  const isLive = turn?.status === "running";
  const shownQuestions = questions.filter(question => isLive || question.answer !== "cancelled");
  const askedApprovals = approvals.filter(approval => approval.answered_at === null || approval.extra.allowed_by === undefined);
  const shownApprovals = askedApprovals.filter(approval => isLive || approval.answered_at === null || keptIDs.has(approval.id) || approvalOutcome(approval).isDenied);
  const items = [
    ...shownApprovals.map(approval => ({ row: approval, item: { type: "approval", key: approval.id, approval } as const })),
    ...shownQuestions.map(question => ({ row: question, item: { type: "question", key: question.id, question } as const })),
  ];
  return items.sort((first, second) => first.row.asked_at - second.row.asked_at || first.row.position - second.row.position).map(({ item }) => item);
}

function isAnswered(item: ThreadItem): boolean {
  if (item.type === "approval") return item.approval.answered_at !== null;
  return item.type === "question" && item.question.answered_at !== null;
}

/** What a running turn says about itself. A call in progress has its own clock, and a request waits, so nothing more is said. */
function runningStatus(turn: TurnRow, isExplained: boolean, hasRunningLane: boolean, isStopping: boolean): ThreadItem[] {
  const item = { type: "working", key: `${turn.id}-end`, startedAt: turn.started_at } as const;
  if (isStopping) return [{ ...item, status: "stopping" }];
  if (turn.stalled) return [{ ...item, status: "stalled" }];
  return isExplained ? [] : [{ ...item, status: hasRunningLane ? "lanesWorking" : "working" }];
}

/** One line for each artefact that a turn made or changed, in the order it did. */
function artefactItems(turnID: string, artefacts: Artefact[]): ThreadItem[] {
  return artefacts
    .flatMap(artefact => {
      const version = artefact.versions.findLast(candidate => candidate.turn_id === turnID);
      return version ? [{ type: "artefact", key: `${turnID}-${artefact.row.id}`, artefact, version } as const] : [];
    })
    .sort((first, second) => first.version.seen_at - second.version.seen_at);
}

/** Where an answered request belongs. A child's own positions say nothing about its parent's turn, so what a child asked goes last. */
function requestPosition(item: ThreadItem, turnID: string): number {
  const row = item.type === "approval" ? item.approval : item.type === "question" ? item.question : undefined;
  return row?.turn_id === turnID ? row.position : Infinity;
}

/**
 * What the turn did, in the order it did it. The calls between two texts are one group, with the thoughts between them in front.
 * `placed` are things that are already drawn as one item, each with its position.
 */
function workInOrder(messages: MessageRow[], toolCalls: ToolCallRow[], writes: ArtefactWrites, placed: { position: number; item: ThreadItem }[]): ThreadItem[] {
  const rows = [...messages.map(message => ({ position: message.position, message })), ...toolCalls.map(toolCall => ({ position: toolCall.position, toolCall })), ...placed].sort(
    (first, second) => first.position - second.position
  );
  const items: ThreadItem[] = [];
  let thoughts: MessageRow[] = [];
  let calls: ToolCallRow[] = [];
  const endRun = () => {
    items.push(...messageItems(thoughts));
    if (calls.length > 0) items.push({ type: "tools", key: `${calls[0].id}-tools`, toolCalls: calls, writes });
    thoughts = [];
    calls = [];
  };
  for (const row of rows) {
    if ("toolCall" in row) calls.push(row.toolCall);
    else if ("message" in row && row.message.role === "thought") thoughts.push(row.message);
    else {
      endRun();
      items.push(...("message" in row ? messageItems([row.message]) : [row.item]));
    }
  }
  endRun();
  return items;
}

/** Marks each prompt after the first one of a turn, which went into it while it ran. */
function markPromptsInTurn(items: ThreadItem[]): ThreadItem[] {
  const first = items.find(item => item.type === "prompt");
  return items.map(item => (item.type === "prompt" && item !== first ? { ...item, isInTurn: true } : item));
}

function turnItems(loaded: LoadedTurn, rows: ChatRows, { isStopping, keptIDs }: ThreadOptions): ThreadItem[] {
  const { id, turn, messages, toolCalls, approvals, questions } = loaded;
  // A subagent can outlive its turn. What it does then is in a later one.
  const lanes = turnLanes(id, rows);
  // A call that was denied didn't run. Its approval says so.
  const deniedIDs = new Set(approvals.filter(approval => approvalOutcome(approval).isDenied).map(approval => approval.tool_call_id));
  // A call that started a subagent is drawn by its lane.
  const startingIDs = new Set(lanes.flatMap(lane => (lane.type === "subagent" ? (lane.subagent.agent_tool_id ?? []) : [])));
  // A call that asked something is drawn by its question.
  const askingIDs = new Set(questions.filter(question => question.answer !== "cancelled").map(question => question.tool_call_id));
  const isDrawnElsewhere = (toolCall: ToolCallRow) => deniedIDs.has(toolCall.id) || askingIDs.has(toolCall.id) || startingIDs.has(toolCall.agent_tool_id);
  const ownCalls = toolCalls.filter(toolCall => toolCall.subagent_id === null && !isDrawnElsewhere(toolCall));

  const writes = findArtefactWrites(id, ownCalls, rows.artefacts);

  const isLive = turn?.status === "running";
  const unfinished = isLive ? ownCalls.filter(isRunning) : [];
  const finished = ownCalls.filter(toolCall => !unfinished.includes(toolCall));
  // A call that waits for an approval is drawn by the approval.
  const waitingIDs = new Set(approvals.filter(approval => approval.answered_at === null).map(approval => approval.tool_call_id));
  const running = unfinished.filter(toolCall => !waitingIDs.has(toolCall.id));
  const requests = requestItems(loaded, keptIDs);
  const openRequests = requests.filter(item => !isAnswered(item));
  const placed = requests.filter(isAnswered).map(item => ({ position: requestPosition(item, id), item }));
  if (lanes.length > 0) {
    const starts = toolCalls.filter(toolCall => startingIDs.has(toolCall.agent_tool_id)).map(toolCall => toolCall.position);
    const reply = messages.findLast(message => message.role === "agent" && message.subagent_id === null)?.text ?? "";
    const comparisons = groupByPrompt(lanes.flatMap(lane => (lane.type === "child" ? lane.chat : [])));
    placed.push({ position: Math.min(...starts, Infinity), item: { type: "lanes", key: `${id}-lanes`, turn, reply, lanes, comparisons } });
  }
  // What an answer was sent as is on the line of its question already. What a turn of the kind `summary` was asked is not the user's.
  const isUnneeded = (message: MessageRow) => (turn?.kind === "answer" || turn?.kind === "summary") && message.role === "user";
  const items = markPromptsInTurn(
    workInOrder(
      messages.filter(message => message.subagent_id === null && !isUnneeded(message)),
      finished,
      writes,
      placed
    )
  );
  items.push(...artefactItems(id, rows.artefacts));
  for (const toolCall of running) items.push({ type: "runningTool", key: toolCall.id, toolCall, writes });
  items.push(...openRequests);

  if (!turn || turn.status === "ended") return items;
  const hasRunningLane = lanes.some(lane => laneStatus(lane).endedAt === null);
  if (turn.status === "running") items.push(...runningStatus(turn, running.length + openRequests.length > 0, hasRunningLane, isStopping));
  else items.push({ type: "ending", key: `${id}-end`, status: turn.status, error: turn.error });
  return items;
}

function segmentStart(segment: SegmentRow, previous: SegmentRow | undefined): SegmentStart {
  if (segment.fork_of !== null) return "copied";
  if (previous) return "handed_over";
  return segment.source === "live" ? "new" : "outside";
}

/** The line where the chat starts, where another agent takes over, or where jdesk continues a chat from outside in a copy. */
function segmentItems(segment: SegmentRow, previous: SegmentRow | undefined): ThreadItem[] {
  const start = segmentStart(segment, previous);
  if (start === "handed_over" && previous?.agent === segment.agent) return [];
  const items: ThreadItem[] = [{ type: "segment", key: segment.id, agent: segment.agent, before: start === "handed_over" ? (previous?.agent ?? null) : null, start, startedAt: segment.started_at }];
  if (segment.read_short) items.push({ type: "shortened", key: `${segment.id}-shortened` });
  return items;
}

interface ThreadOptions {
  /** True from the click on Stop until the turn has ended. */
  isStopping: boolean;
  /** Approvals to show for good. */
  keptIDs: ReadonlySet<string>;
}

/**
 * Turns a chat's rows into what the thread draws, oldest first. `hasOlder` is true while older rows are not loaded. The line of
 * the oldest segment then waits, because the segment may start further up. A chat that was just handed over ends with the line of its new
 * agent, before any turn.
 */
export function buildThread(rows: ChatRows, hasOlder: boolean, options: ThreadOptions = { isStopping: false, keptIDs: new Set() }): ThreadItem[] {
  const segments = rows.segments.filter(segment => !segment.hidden);
  const hiddenIDs = new Set(rows.segments.filter(segment => segment.hidden).map(segment => segment.id));
  const items: ThreadItem[] = [];
  let current: SegmentRow | undefined;
  collectTurns(rows).forEach((loaded, index) => {
    const segmentID = loaded.turn?.segment_id;
    if (segmentID !== undefined && hiddenIDs.has(segmentID)) return;
    const segment = segments.find(candidate => candidate.id === segmentID);
    if (segment && segment !== current) {
      const mayStartFurtherUp = hasOlder && index === 0;
      if (!mayStartFurtherUp) items.push(...segmentItems(segment, current ?? segments[segments.indexOf(segment) - 1]));
      current = segment;
    }
    items.push(...turnItems(loaded, rows, options));
  });
  const newest = segments.at(-1);
  if (current && newest && newest !== current) items.push(...segmentItems(newest, current));
  return items;
}
