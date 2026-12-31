import type { StreamMessage } from "$lib/messages/notifications";
import type { ChatRow, MessageRow, ProjectRow, SegmentRow, TableRow, ToolCallRow, TurnRow } from "$lib/messages/rows";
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
}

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
  private readonly histories = new Map<string, ChatHistory>();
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

  /** Messages and tool calls are kept only for a chat whose history is held. The rest are read when their chat is opened. */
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
    };
  }

  dropChat(chatID: string): void {
    const segmentIDs = new Set([...this.segments.values()].filter(segment => segment.chat_id === chatID).map(segment => segment.id));
    for (const turn of this.turns.values()) if (segmentIDs.has(turn.segment_id)) this.turns.delete(turn.id);
    for (const segmentID of segmentIDs) this.segments.delete(segmentID);
    for (const message of this.messages.values()) if (message.chat_id === chatID) this.messages.delete(message.id);
    for (const toolCall of this.toolCalls.values()) if (toolCall.chat_id === chatID) this.toolCalls.delete(toolCall.id);
    this.histories.delete(chatID);
    this.chats.delete(chatID);
    this.listeners.notify();
  }

  clear(): void {
    for (const table of [this.chats, this.projects, this.segments, this.turns, this.messages, this.toolCalls, this.histories]) table.clear();
    this.listeners.notify();
  }
}
