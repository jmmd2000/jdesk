import type { Artefact, ChatRows } from "$lib/data/rowStore";
import type { Agent, Attachment, ApprovalRow, ArtefactVersionRow, MessageRow, QuestionRow, SegmentRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { approvalOutcome } from "./approvals";

/** One thing the thread draws. `key` stays the same while the thing grows. */
export type ThreadItem =
  | { type: "segment"; key: string; agent: Agent; isContinued: boolean; startedAt: number }
  | { type: "prompt"; key: string; text: string; attachments: Attachment[] }
  | { type: "handover"; key: string; text: string }
  | { type: "reply"; key: string; text: string; thoughts: string[] }
  /** Thinking with no reply after it yet. */
  | { type: "thoughts"; key: string; thoughts: string[] }
  | { type: "tools"; key: string; toolCalls: ToolCallRow[]; subagentCount: number }
  /** An artefact that the turn made or changed, at the last version it left. */
  | { type: "artefact"; key: string; artefact: Artefact; version: ArtefactVersionRow }
  | { type: "runningTool"; key: string; toolCall: ToolCallRow }
  | { type: "approval"; key: string; approval: ApprovalRow }
  | { type: "question"; key: string; question: QuestionRow }
  | { type: "working"; key: string; startedAt: number; status: "working" | "stalled" | "stopping" }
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

function collectTurns({ turns, messages, toolCalls, approvals, questions }: ChatRows): LoadedTurn[] {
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
  for (const approval of approvals) find(approval).approvals.push(approval);
  for (const question of questions) find(question).questions.push(question);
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
        items.push({ type: "prompt", key: message.id, text: message.text, attachments: message.attachments });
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

/**
 * Approvals and questions in order. Once the turn is over, an approval that was allowed is left out, because its call is with
 * the others. So is a request that the end of the turn cancelled.
 */
function requestItems({ turn, approvals, questions }: LoadedTurn, keptIDs: ReadonlySet<string>): ThreadItem[] {
  const isLive = turn?.status === "running";
  const shownQuestions = questions.filter(question => isLive || question.answer !== "cancelled");
  const shownApprovals = approvals.filter(approval => isLive || keptIDs.has(approval.id) || approvalOutcome(approval).isDenied);
  const items = [
    ...shownApprovals.map(approval => ({ position: approval.position, item: { type: "approval", key: approval.id, approval } as const })),
    ...shownQuestions.map(question => ({ position: question.position, item: { type: "question", key: question.id, question } as const })),
  ];
  return items.sort((first, second) => first.position - second.position).map(({ item }) => item);
}

function isAnswered(item: ThreadItem): boolean {
  if (item.type === "approval") return item.approval.answered_at !== null;
  return item.type === "question" && item.question.answered_at !== null;
}

/** What a running turn says about itself. A call in progress has its own clock, and a request waits, so nothing more is said. */
function runningStatus(turn: TurnRow, isExplained: boolean, isStopping: boolean): ThreadItem[] {
  const item = { type: "working", key: `${turn.id}-end`, startedAt: turn.started_at } as const;
  if (isStopping) return [{ ...item, status: "stopping" }];
  if (turn.stalled) return [{ ...item, status: "stalled" }];
  return isExplained ? [] : [{ ...item, status: "working" }];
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

function turnItems(loaded: LoadedTurn, artefacts: Artefact[], isStopping: boolean, keptIDs: ReadonlySet<string>): ThreadItem[] {
  const { id, turn, messages, toolCalls, approvals } = loaded;
  // A subagent's own messages and calls are counted, not drawn.
  const items = messageItems(messages.filter(message => message.subagent_id === null));
  // A call that was denied didn't run. Its approval says so.
  const deniedIDs = new Set(approvals.filter(approval => approvalOutcome(approval).isDenied).map(approval => approval.tool_call_id));
  const ownCalls = toolCalls.filter(toolCall => toolCall.subagent_id === null && !deniedIDs.has(toolCall.id));
  const subagentCount = new Set([...messages, ...toolCalls].flatMap(row => row.subagent_id ?? [])).size;

  const isLive = turn?.status === "running";
  const unfinished = isLive ? ownCalls.filter(isRunning) : [];
  const finished = ownCalls.filter(toolCall => !unfinished.includes(toolCall));
  // A call that waits for an approval is drawn by the approval.
  const waitingIDs = new Set(approvals.filter(approval => approval.answered_at === null).map(approval => approval.tool_call_id));
  const running = unfinished.filter(toolCall => !waitingIDs.has(toolCall.id));
  const requests = requestItems(loaded, keptIDs);
  const openRequests = requests.filter(item => !isAnswered(item));
  if (finished.length > 0 || subagentCount > 0) items.push({ type: "tools", key: `${id}-tools`, toolCalls: finished, subagentCount });
  items.push(...artefactItems(id, artefacts));
  items.push(...requests.filter(isAnswered));
  for (const toolCall of running) items.push({ type: "runningTool", key: toolCall.id, toolCall });
  items.push(...openRequests);

  if (!turn || turn.status === "ended") return items;
  if (turn.status === "running") items.push(...runningStatus(turn, running.length + openRequests.length > 0, isStopping));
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
 * Stop until the turn has ended. `keptIDs` are approvals to show for good.
 */
export function buildThread(rows: ChatRows, hasOlder: boolean, isStopping = false, keptIDs: ReadonlySet<string> = new Set()): ThreadItem[] {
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
    items.push(...turnItems(loaded, rows.artefacts, isStopping, keptIDs));
  });
  return items;
}
