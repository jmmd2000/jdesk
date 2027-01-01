import type { StreamMessage } from "$lib/messages/notifications";
import type { Agent, ApprovalRow, ArtefactRow, ArtefactVersionRow, ChatRow, ChildChat, LayoutRow, MessageRow } from "$lib/messages/rows";
import type { SummaryRow, OutsideSessionRow, ProjectRow, QuestionRow, SegmentRow, SubagentRow, TableRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { Listeners } from "./listeners";

/** How much of one chat's history is held. */
export interface ChatHistory {
  /** The state of the newest page. Loading an older one leaves it at "ready". */
  status: "loading" | "ready" | "failed";
  /** The position to ask for next. Null once the first row is in. */
  before: number | null;
}

/** One chat's rows, in the order the thread shows them. The approvals and questions of its children are after its own. */
export interface ChatRows {
  segments: SegmentRow[];
  turns: Map<string, TurnRow>;
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
  subagents: SubagentRow[];
  /** The chats that its turns started, oldest first. */
  children: ChildChat[];
  approvals: ApprovalRow[];
  questions: QuestionRow[];
  artefacts: Artefact[];
}

/** An artefact with its versions, oldest first. There is always at least one. */
export interface Artefact {
  row: ArtefactRow;
  versions: ArtefactVersionRow[];
}

/** An approval or a question that waits for an answer. */
export type OpenRequest = { type: "approval"; row: ApprovalRow } | { type: "question"; row: QuestionRow };

/** What can be loaded of a chat as a whole, however old: its changes to files, its artefacts, and its subagents. */
export const chatParts = ["changes", "artefacts", "subagents"] as const;
export type ChatPart = (typeof chatParts)[number];

/** How long new text waits at most before it is drawn, in milliseconds. */
const textPause = 50;

type LoadStatus = "loading" | "ready" | "failed";

function isChild(chat: ChatRow): chat is ChildChat {
  return chat.child !== null;
}

/** Puts a row in its table, unless the copy held is as new. */
function keepNewer<Row extends { id: string; change: number }>(table: Map<string, Row>, row: Row): void {
  const held = table.get(row.id);
  if (held && held.change >= row.change) return;
  table.set(row.id, row);
}

function removeRows<Row>(table: Map<string, Row>, isRemoved: (row: Row) => boolean): void {
  for (const [id, row] of table) if (isRemoved(row)) table.delete(id);
}

/** Holds the rows the interface draws. Rows can arrive in any order and more than once, and the newest copy of each is kept. */
export class RowStore {
  private readonly chats = new Map<string, ChatRow>();
  private readonly projects = new Map<string, ProjectRow>();
  private readonly outsideSessions = new Map<string, OutsideSessionRow>();
  private readonly segments = new Map<string, SegmentRow>();
  private readonly turns = new Map<string, TurnRow>();
  private readonly messages = new Map<string, MessageRow>();
  private readonly toolCalls = new Map<string, ToolCallRow>();
  private readonly subagents = new Map<string, SubagentRow>();
  private readonly summaries = new Map<string, SummaryRow>();
  private readonly approvals = new Map<string, ApprovalRow>();
  private readonly questions = new Map<string, QuestionRow>();
  private readonly histories = new Map<string, ChatHistory>();
  private readonly artefacts = new Map<string, ArtefactRow>();
  private readonly artefactVersions = new Map<string, ArtefactVersionRow>();
  private readonly partStatuses: Record<ChatPart, Map<string, LoadStatus>> = { changes: new Map(), artefacts: new Map(), subagents: new Map() };
  private currentGalleryStatus: LoadStatus | undefined;
  private savedLayout: LayoutRow | null | undefined;
  private readonly listeners = new Listeners();
  private textTimer: ReturnType<typeof setTimeout> | undefined;
  private textToldAt = 0;

  subscribe(callback: () => void): () => void {
    return this.listeners.add(callback);
  }

  listChats(): ChatRow[] {
    return [...this.chats.values()];
  }

  findChat(chatID: string): ChatRow | undefined {
    return this.chats.get(chatID);
  }

  /** The sessions from outside jdesk that are not chats yet. */
  listUnopenedSessions(): OutsideSessionRow[] {
    return [...this.outsideSessions.values()].filter(session => session.chat_id === null && !session.hidden);
  }

  findOutsideSession(sessionID: string): OutsideSessionRow | undefined {
    return this.outsideSessions.get(sessionID);
  }

  /** The session that a chat was brought in from. */
  findSessionOf(chatID: string): OutsideSessionRow | undefined {
    return [...this.outsideSessions.values()].find(session => session.chat_id === chatID);
  }

  listProjects(): ProjectRow[] {
    return [...this.projects.values()];
  }

  findProject(projectID: string | null): ProjectRow | undefined {
    return projectID === null ? undefined : this.projects.get(projectID);
  }

  findHistory(chatID: string): ChatHistory | undefined {
    return this.histories.get(chatID);
  }

  setHistory(chatID: string, history: ChatHistory): void {
    this.histories.set(chatID, history);
    this.listeners.notify();
  }

  findPartStatus(part: ChatPart, chatID: string): LoadStatus | undefined {
    return this.partStatuses[part].get(chatID);
  }

  setPartStatus(part: ChatPart, chatID: string, status: LoadStatus): void {
    this.partStatuses[part].set(chatID, status);
    this.listeners.notify();
  }

  /** Whether the artefacts of every chat are held. */
  get galleryStatus(): LoadStatus | undefined {
    return this.currentGalleryStatus;
  }

  setGalleryStatus(status: LoadStatus): void {
    this.currentGalleryStatus = status;
    this.listeners.notify();
  }

  /** Undefined until the helper was asked, and null when it has none. */
  get layout(): LayoutRow | null | undefined {
    return this.savedLayout;
  }

  /** Keeps the layout the helper answered with, unless a newer one arrived meanwhile. */
  setLayout(row: LayoutRow | null): void {
    if (row) this.keepLayout(row);
    else this.savedLayout ??= null;
    this.listeners.notify();
  }

  private keepLayout(row: LayoutRow): void {
    if (this.savedLayout && this.savedLayout.change >= row.change) return;
    this.savedLayout = row;
  }

  /**
   * Messages, tool calls and subagents are kept only for a chat whose history is held. The rest are read when their chat is opened.
   * An approval or a question is always kept, because the Desk shows the open ones of every chat. So is an artefact, for the gallery,
   * and a summary, for a new chat in the same project.
   */
  apply(rows: TableRow[]): void {
    for (const row of rows) this.keep(row);
    this.listeners.notify();
  }

  // eslint-disable-next-line complexity -- one flat case for each table
  private keep(entry: TableRow): void {
    switch (entry.table) {
      case "chat":
        // It has no message yet, and is no chat for the user until it has.
        if (entry.row.origin === "prepared") return;
        return keepNewer(this.chats, entry.row);
      case "project":
        return keepNewer(this.projects, entry.row);
      case "outside_session":
        return keepNewer(this.outsideSessions, entry.row);
      case "segment":
        return keepNewer(this.segments, entry.row);
      case "turn":
        return keepNewer(this.turns, entry.row);
      case "message":
        if (this.histories.has(entry.row.chat_id)) keepNewer(this.messages, entry.row);
        return;
      case "tool_call":
        if (this.histories.has(entry.row.chat_id)) keepNewer(this.toolCalls, entry.row);
        return;
      case "subagent":
        if (this.histories.has(entry.row.chat_id)) keepNewer(this.subagents, entry.row);
        return;
      case "summary":
        return keepNewer(this.summaries, entry.row);
      case "approval":
        return keepNewer(this.approvals, entry.row);
      case "question":
        return keepNewer(this.questions, entry.row);
      case "layout":
        return this.keepLayout(entry.row);
      case "artefact":
        return keepNewer(this.artefacts, entry.row);
      case "artefact_version":
        return keepNewer(this.artefactVersions, entry.row);
    }
  }

  /**
   * Adds new text to a reply that is still being written. Text that starts past the end of the copy held is dropped,
   * because the helper soon sends the whole row again.
   */
  applyStream({ id, offset, text }: StreamMessage): void {
    const message = this.messages.get(id);
    if (!message || message.final) return;
    const isAheadOfCopy = offset > message.text.length;
    const isAlreadyHeld = offset + text.length <= message.text.length;
    if (isAheadOfCopy || isAlreadyHeld) return;
    this.messages.set(id, { ...message, text: message.text.slice(0, offset) + text });
    this.tellOfText();
  }

  /** An agent can send its text in fifty pieces a second, and each time it is drawn costs the same. */
  private tellOfText(): void {
    if (this.textTimer !== undefined) return;
    const wait = Math.max(0, this.textToldAt + textPause - performance.now());
    this.textTimer = setTimeout(() => {
      this.textTimer = undefined;
      this.textToldAt = performance.now();
      this.listeners.notify();
    }, wait);
  }

  /** A row before the pages loaded so far can arrive when it changes. It is held, and left out until its page is loaded. */
  chatRows(chatID: string): ChatRows {
    const before = this.histories.get(chatID)?.before ?? null;
    const isLoaded = (row: { chat_id: string; position: number }) => row.chat_id === chatID && (before === null || row.position >= before);
    const byPosition = (first: { position: number }, second: { position: number }) => first.position - second.position;
    const children = this.childChats(chatID);
    const childRows = <Row extends { chat_id: string; asked_at: number }>(table: Map<string, Row>) =>
      children.flatMap(child => [...table.values()].filter(row => row.chat_id === child.id)).sort((first, second) => first.asked_at - second.asked_at);
    return {
      segments: [...this.segments.values()].filter(segment => segment.chat_id === chatID).sort(byPosition),
      turns: this.turns,
      messages: [...this.messages.values()].filter(isLoaded).sort(byPosition),
      toolCalls: [...this.toolCalls.values()].filter(isLoaded).sort(byPosition),
      subagents: this.chatSubagents(chatID),
      children,
      approvals: [...[...this.approvals.values()].filter(isLoaded).sort(byPosition), ...childRows(this.approvals)],
      questions: [...[...this.questions.values()].filter(isLoaded).sort(byPosition), ...childRows(this.questions)],
      artefacts: this.chatArtefacts(chatID),
    };
  }

  /** The subagents held of a chat, oldest first. Those from before the loaded pages are in it too. */
  chatSubagents(chatID: string): SubagentRow[] {
    return [...this.subagents.values()].filter(subagent => subagent.chat_id === chatID).sort((first, second) => first.started_at - second.started_at || first.id.localeCompare(second.id));
  }

  /** The chats that a chat's turns started, oldest first. */
  childChats(chatID: string): ChildChat[] {
    return [...this.chats.values()]
      .filter(isChild)
      .filter(chat => chat.child.parent_chat_id === chatID)
      .sort((first, second) => first.child.started_at - second.child.started_at || first.id.localeCompare(second.id));
  }

  /** The newest summary that is wanted, such as those of one chat. */
  newestSummary(isWanted: (summary: SummaryRow) => boolean): SummaryRow | undefined {
    return [...this.summaries.values()].filter(isWanted).sort((first, second) => second.written_at - first.written_at || second.change - first.change)[0];
  }

  /** The artefacts held, of every chat, with the newest version first. */
  listArtefacts(): Artefact[] {
    const versions = Map.groupBy(this.artefactVersions.values(), version => version.artefact_id);
    return [...this.artefacts.values()]
      .map(row => ({ row, versions: (versions.get(row.id) ?? []).toSorted((first, second) => first.position - second.position) }))
      .filter(artefact => artefact.versions.length > 0)
      .sort((first, second) => (second.versions.at(-1)?.seen_at ?? 0) - (first.versions.at(-1)?.seen_at ?? 0) || first.row.path.localeCompare(second.row.path));
  }

  chatArtefacts(chatID: string): Artefact[] {
    return this.listArtefacts().filter(artefact => artefact.row.chat_id === chatID);
  }

  /** The calls of a chat that changed a file, oldest first. Those from before the loaded pages are in it too. */
  changingCalls(chatID: string): ToolCallRow[] {
    return [...this.toolCalls.values()]
      .filter(toolCall => toolCall.chat_id === chatID && toolCall.status === "completed" && toolCall.diffs.length > 0)
      .sort((first, second) => first.position - second.position);
  }

  findToolCall(toolCallID: string): ToolCallRow | undefined {
    return this.toolCalls.get(toolCallID);
  }

  /** The agent that asks for something: the one its turn runs in. The chat can be with another one by now. */
  askingAgent(request: { turn_id: string; chat_id: string }): Agent | null {
    const segment = this.segments.get(this.turns.get(request.turn_id)?.segment_id ?? "");
    return segment?.agent ?? this.chats.get(request.chat_id)?.agent ?? null;
  }

  /** Whether the times of a turn are known. The history of a session from outside jdesk has none, so its rows have the time of the session. */
  hasTimes(turnID: string): boolean {
    const segmentID = this.turns.get(turnID)?.segment_id ?? "";
    return (this.segments.get(segmentID)?.source ?? "live") === "live";
  }

  /** What a chat and its children wait for, oldest first. */
  openRequests(chatID: string): OpenRequest[] {
    const chatIDs = new Set([chatID, ...this.childChats(chatID).map(child => child.id)]);
    const isOpen = (row: { chat_id: string; answered_at: number | null }) => chatIDs.has(row.chat_id) && row.answered_at === null;
    const approvals = [...this.approvals.values()].filter(isOpen).map((row): OpenRequest => ({ type: "approval", row }));
    const questions = [...this.questions.values()].filter(isOpen).map((row): OpenRequest => ({ type: "question", row }));
    return [...approvals, ...questions].sort((first, second) => first.row.asked_at - second.row.asked_at || first.row.position - second.row.position);
  }

  /** The highest change number among the rows of a chat's thread. The chat's own row is left out, because marking a chat as seen changes it. */
  latestChange(chatID: string): number {
    const { segments, turns, messages, toolCalls, approvals, questions } = this.chatRows(chatID);
    const segmentIDs = new Set(segments.map(segment => segment.id));
    const ownTurns = [...turns.values()].filter(turn => segmentIDs.has(turn.segment_id));
    return [...ownTurns, ...messages, ...toolCalls, ...approvals, ...questions].reduce((latest, row) => Math.max(latest, row.change), 0);
  }

  /** Takes a chat out with everything held of it. */
  removeChat(chatID: string): void {
    this.dropChatRows(chatID);
    this.chats.delete(chatID);
    this.listeners.notify();
  }

  /**
   * Drops what is held of a chat, except its own row, which has the messages that wait in it. A row that changed after `upToChange` stays.
   */
  dropChatRows(chatID: string, upToChange = Infinity): void {
    const isOwn = (row: { chat_id: string }) => row.chat_id === chatID;
    const isOld = (row: { change: number }) => row.change <= upToChange;
    const isDropped = (row: { chat_id: string; change: number }) => isOwn(row) && isOld(row);
    const segmentIDs = new Set([...this.segments.values()].filter(isOwn).map(segment => segment.id));
    const artefactIDs = new Set([...this.artefacts.values()].filter(isOwn).map(artefact => artefact.id));
    removeRows(this.turns, turn => isOld(turn) && segmentIDs.has(turn.segment_id));
    removeRows(this.artefactVersions, version => isOld(version) && artefactIDs.has(version.artefact_id));
    removeRows(this.segments, isDropped);
    removeRows(this.messages, isDropped);
    removeRows(this.toolCalls, isDropped);
    removeRows(this.subagents, isDropped);
    removeRows(this.summaries, isDropped);
    removeRows(this.approvals, isDropped);
    removeRows(this.questions, isDropped);
    removeRows(this.artefacts, isDropped);
    this.histories.delete(chatID);
    for (const part of chatParts) this.partStatuses[part].delete(chatID);
    // A chat that was rebuilt still has its artefacts, so the gallery is read again.
    this.currentGalleryStatus = undefined;
    this.listeners.notify();
  }

  clear(): void {
    for (const table of [this.chats, this.projects, this.segments, this.turns, this.messages, this.toolCalls, this.subagents, this.summaries]) table.clear();
    for (const table of [this.outsideSessions, this.approvals, this.questions, this.artefacts, this.artefactVersions, this.histories]) table.clear();
    for (const part of chatParts) this.partStatuses[part].clear();
    this.currentGalleryStatus = undefined;
    this.savedLayout = undefined;
    this.listeners.notify();
  }
}
