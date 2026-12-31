import type { StreamMessage } from "$lib/messages/notifications";
import type { ApprovalRow, ArtefactRow, ArtefactVersionRow, ChatRow, LayoutRow, MessageRow, ProjectRow, QuestionRow, SegmentRow, TableRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
import { Listeners } from "./listeners";

/** How much of one chat's history is held. */
export interface ChatHistory {
  /** The state of the newest page. Loading an older one leaves it at "ready". */
  status: "loading" | "ready" | "failed";
  /** The position to ask for next. Null once the first row is in. */
  before: number | null;
}

/** One chat's rows, in the order the thread shows them. */
export interface ChatRows {
  segments: SegmentRow[];
  turns: Map<string, TurnRow>;
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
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

/** What can be loaded of a chat as a whole, however old: its changes to files, and its artefacts. */
export type ChatPart = "changes" | "artefacts";

type LoadStatus = "loading" | "ready" | "failed";

/** Puts a row in its table, unless the copy held is as new. */
function keepNewer<Row extends { id: string; change: number }>(table: Map<string, Row>, row: Row): void {
  const held = table.get(row.id);
  if (held && held.change >= row.change) return;
  table.set(row.id, row);
}

/** Holds the rows the interface draws. Rows can arrive in any order and more than once, and the newest copy of each is kept. */
export class RowStore {
  private readonly chats = new Map<string, ChatRow>();
  private readonly projects = new Map<string, ProjectRow>();
  private readonly segments = new Map<string, SegmentRow>();
  private readonly turns = new Map<string, TurnRow>();
  private readonly messages = new Map<string, MessageRow>();
  private readonly toolCalls = new Map<string, ToolCallRow>();
  private readonly approvals = new Map<string, ApprovalRow>();
  private readonly questions = new Map<string, QuestionRow>();
  private readonly histories = new Map<string, ChatHistory>();
  private readonly artefacts = new Map<string, ArtefactRow>();
  private readonly artefactVersions = new Map<string, ArtefactVersionRow>();
  private readonly partStatuses: Record<ChatPart, Map<string, LoadStatus>> = { changes: new Map(), artefacts: new Map() };
  private currentGalleryStatus: LoadStatus | undefined;
  private savedLayout: LayoutRow | null | undefined;
  private readonly listeners = new Listeners();

  subscribe(callback: () => void): () => void {
    return this.listeners.add(callback);
  }

  listChats(): ChatRow[] {
    return [...this.chats.values()];
  }

  findChat(chatID: string): ChatRow | undefined {
    return this.chats.get(chatID);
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
   * Messages and tool calls are kept only for a chat whose history is held. The rest are read when their chat is opened.
   * An approval or a question is always kept, because the Desk shows the open ones of every chat. So is an artefact, for the gallery.
   */
  apply(rows: TableRow[]): void {
    for (const row of rows) this.keep(row);
    this.listeners.notify();
  }

  private keep(entry: TableRow): void {
    switch (entry.table) {
      case "chat":
        return keepNewer(this.chats, entry.row);
      case "project":
        return keepNewer(this.projects, entry.row);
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
    this.listeners.notify();
  }

  /** A row before the pages loaded so far can arrive when it changes. It is held, and left out until its page is loaded. */
  chatRows(chatID: string): ChatRows {
    const before = this.histories.get(chatID)?.before ?? null;
    const isLoaded = (row: { chat_id: string; position: number }) => row.chat_id === chatID && (before === null || row.position >= before);
    const byPosition = (first: { position: number }, second: { position: number }) => first.position - second.position;
    return {
      segments: [...this.segments.values()].filter(segment => segment.chat_id === chatID).sort(byPosition),
      turns: this.turns,
      messages: [...this.messages.values()].filter(isLoaded).sort(byPosition),
      toolCalls: [...this.toolCalls.values()].filter(isLoaded).sort(byPosition),
      approvals: [...this.approvals.values()].filter(isLoaded).sort(byPosition),
      questions: [...this.questions.values()].filter(isLoaded).sort(byPosition),
      artefacts: this.chatArtefacts(chatID),
    };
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

  /** What a chat waits for, oldest first. */
  openRequests(chatID: string): OpenRequest[] {
    const isOpen = (row: { chat_id: string; answered_at: number | null }) => row.chat_id === chatID && row.answered_at === null;
    const approvals = [...this.approvals.values()].filter(isOpen).map((row): OpenRequest => ({ type: "approval", row }));
    const questions = [...this.questions.values()].filter(isOpen).map((row): OpenRequest => ({ type: "question", row }));
    return [...approvals, ...questions].sort((first, second) => first.row.position - second.row.position);
  }

  /** The highest change number among the rows of a chat's thread. The chat's own row is left out, because marking a chat as seen changes it. */
  latestChange(chatID: string): number {
    const { segments, turns, messages, toolCalls, approvals, questions } = this.chatRows(chatID);
    const segmentIDs = new Set(segments.map(segment => segment.id));
    const ownTurns = [...turns.values()].filter(turn => segmentIDs.has(turn.segment_id));
    return [...ownTurns, ...messages, ...toolCalls, ...approvals, ...questions].reduce((latest, row) => Math.max(latest, row.change), 0);
  }

  dropChat(chatID: string): void {
    const segmentIDs = new Set([...this.segments.values()].filter(segment => segment.chat_id === chatID).map(segment => segment.id));
    for (const turn of this.turns.values()) if (segmentIDs.has(turn.segment_id)) this.turns.delete(turn.id);
    for (const segmentID of segmentIDs) this.segments.delete(segmentID);
    for (const message of this.messages.values()) if (message.chat_id === chatID) this.messages.delete(message.id);
    for (const toolCall of this.toolCalls.values()) if (toolCall.chat_id === chatID) this.toolCalls.delete(toolCall.id);
    for (const approval of this.approvals.values()) if (approval.chat_id === chatID) this.approvals.delete(approval.id);
    for (const question of this.questions.values()) if (question.chat_id === chatID) this.questions.delete(question.id);
    const artefactIDs = new Set([...this.artefacts.values()].filter(artefact => artefact.chat_id === chatID).map(artefact => artefact.id));
    for (const version of this.artefactVersions.values()) if (artefactIDs.has(version.artefact_id)) this.artefactVersions.delete(version.id);
    for (const artefactID of artefactIDs) this.artefacts.delete(artefactID);
    this.histories.delete(chatID);
    this.partStatuses.changes.delete(chatID);
    this.partStatuses.artefacts.delete(chatID);
    // A chat that was rebuilt still has its artefacts, so the gallery is read again.
    this.currentGalleryStatus = undefined;
    this.chats.delete(chatID);
    this.listeners.notify();
  }

  clear(): void {
    for (const table of [this.chats, this.projects, this.segments, this.turns, this.messages, this.toolCalls, this.approvals, this.questions]) table.clear();
    for (const table of [this.artefacts, this.artefactVersions, this.histories, this.partStatuses.changes, this.partStatuses.artefacts]) table.clear();
    this.currentGalleryStatus = undefined;
    this.savedLayout = undefined;
    this.listeners.notify();
  }
}
