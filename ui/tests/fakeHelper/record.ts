import type { ApprovalRow, ArtefactRow, ArtefactVersionRow, ChatRow, LayoutRow, MessageRow, NoteRow, OutsideSessionRow } from "../../src/lib/messages/rows.ts";
import type { ProjectRow, QuestionRow, SegmentRow, SubagentRow, TableRow, ToolCallRow, TurnRow } from "../../src/lib/messages/rows.ts";
import type { Gone } from "../../src/lib/generated/api.ts";
import { ApiError } from "./apiError.ts";
import { completeRow, type SentRow } from "./sentRows.ts";

type PositionedRow = Extract<SentRow, { table: "message" | "tool_call" | "approval" | "question" }>;
type RowOf<Table extends TableRow["table"]> = Extract<TableRow, { table: Table }>["row"];
/** The record puts in the numbers of the write. */
type Columns<Row> = Omit<Row, "change" | "activity_change">;

export interface HistoryPage {
  rows: SentRow[];
  before: number | null;
}

const positionedTables = new Set(["message", "tool_call", "approval", "question"]);

function isPositioned(entry: SentRow): entry is PositionedRow {
  return positionedTables.has(entry.table);
}

/** The fake helper's tables, in memory. Each write raises the change number, as in the real helper. */
export class FakeRecord {
  private readonly rows = new Map<string, SentRow>();
  /** The deleted chats. A page that was away learns of the deletion from them. */
  private readonly deleted: Gone[] = [];
  change = 0;
  /** Called with each row that is written, as it goes over the connection. */
  onSave: (row: SentRow) => void = () => undefined;

  /** Adds a row or replaces it. */
  save(
    entry:
      | { table: "chat"; row: Columns<ChatRow> }
      | { table: "project"; row: Columns<ProjectRow> }
      | { table: "outside_session"; row: Columns<OutsideSessionRow> }
      | { table: "segment"; row: Columns<SegmentRow> }
      | { table: "turn"; row: Columns<TurnRow> }
      | { table: "message"; row: Columns<MessageRow> }
      | { table: "tool_call"; row: Columns<ToolCallRow> }
      | { table: "subagent"; row: Columns<SubagentRow> }
      | { table: "note"; row: Columns<NoteRow> }
      | { table: "approval"; row: Columns<ApprovalRow> }
      | { table: "question"; row: Columns<QuestionRow> }
      | { table: "layout"; row: Columns<LayoutRow> }
      | { table: "artefact"; row: Columns<ArtefactRow> }
      | { table: "artefact_version"; row: Columns<ArtefactVersionRow> }
  ): void {
    this.change += 1;
    const numbers = entry.table === "chat" ? { change: this.change, activity_change: this.activityChange(entry.row) } : { change: this.change };
    const saved = completeRow({ table: entry.table, row: { ...entry.row, ...numbers } } as TableRow);
    this.rows.set(`${entry.table} ${entry.row.id}`, saved);
    this.onSave(saved);
  }

  /** The number of the write that last changed the time of the chat's last activity. */
  private activityChange({ id, last_activity_at: activityAt }: Columns<ChatRow>): number {
    const held = this.list("chat").find(chat => chat.id === id);
    return held?.last_activity_at === activityAt ? held.activity_change : this.change;
  }

  /** The rows of one table. */
  list<Table extends TableRow["table"]>(table: Table): RowOf<Table>[] {
    return [...this.rows.values()].filter(entry => entry.table === table).map(entry => entry.row as unknown as RowOf<Table>);
  }

  findChat(chatID: string): ChatRow {
    const chat = this.list("chat").find(row => row.id === chatID);
    if (!chat) throw new ApiError("unknown_chat");
    return chat;
  }

  updateChat(chatID: string, columns: Partial<Columns<ChatRow>>): void {
    this.save({ table: "chat", row: { ...this.findChat(chatID), ...columns } });
  }

  /** Removes a chat and every row that belongs to it. */
  deleteChat(chatID: string): Gone {
    this.change += 1;
    const chat = this.findChat(chatID);
    const deleted: Gone = { chat_id: chatID, generation: chat.generation + 1, change: this.change };
    this.deleted.push(deleted);
    const segmentIDs = new Set(
      this.list("segment")
        .filter(segment => segment.chat_id === chatID)
        .map(segment => segment.id)
    );
    for (const [key, { table, row }] of this.rows) {
      const isOwn = (table === "chat" && row.id === chatID) || (table === "turn" && segmentIDs.has(row.segment_id)) || (table !== "outside_session" && "chat_id" in row && row.chat_id === chatID);
      if (isOwn) this.rows.delete(key);
    }
    return deleted;
  }

  /** The session that a deleted chat came from is not listed again. */
  hideSession(chatID: string): void {
    for (const session of this.list("outside_session")) {
      if (session.chat_id === chatID) this.save({ table: "outside_session", row: { ...session, hidden: true } });
    }
  }

  findSegment(chatID: string): SegmentRow {
    const segment = this.list("segment").findLast(row => row.chat_id === chatID);
    if (!segment) throw new Error("No such segment");
    return segment;
  }

  findRunningTurn(chatID: string): TurnRow | undefined {
    const segmentIDs = new Set(
      this.list("segment")
        .filter(segment => segment.chat_id === chatID)
        .map(segment => segment.id)
    );
    return this.list("turn").find(turn => segmentIDs.has(turn.segment_id) && turn.status === "running");
  }

  /** The place after the last row of a chat's thread. */
  nextPosition(chatID: string): number {
    return this.positionedRows(chatID).reduce((last, entry) => Math.max(last, entry.row.position), 0) + 1;
  }

  /** The chats, the projects and the sessions from outside, each chat's newest note, and what the chats wait for. */
  listChats(): SentRow[] {
    const newestNotes = new Map(this.list("note").map(note => [note.chat_id, note.id]));
    return [...this.rows.values()].filter(entry => {
      if (entry.table === "approval" || entry.table === "question") return entry.row.answered_at === null;
      if (entry.table === "note") return newestNotes.get(entry.row.chat_id) === entry.row.id;
      return entry.table === "chat" || entry.table === "project" || entry.table === "outside_session";
    });
  }

  /** The newest rows before a position, with their turns, subagents and segments. */
  historyPage(chatID: string, before: number | null, limit: number): HistoryPage {
    const earlier = this.positionedRows(chatID)
      .filter(entry => before === null || entry.row.position < before)
      .sort((first, second) => second.row.position - first.row.position);
    const page = earlier.slice(0, limit);
    return { rows: [...this.turnsAndSegments(chatID, page), ...page], before: earlier.length > limit ? (page.at(-1)?.row.position ?? null) : null };
  }

  /** Every call of a chat that changed a file, with its turn and the chat's segments. */
  chatChanges(chatID: string): SentRow[] {
    const calls = this.positionedRows(chatID).filter(entry => entry.table === "tool_call" && entry.row.diffs.length > 0);
    return [...this.turnsAndSegments(chatID, calls), ...calls];
  }

  /** Every subagent of a chat, with its turn and the chat's segments. */
  listSubagents(chatID: string): SentRow[] {
    return this.turnsAndSegments(chatID, this.positionedRows(chatID));
  }

  private chatSubagents(chatID: string): SentRow[] {
    return [...this.rows.values()].filter(entry => entry.table === "subagent" && entry.row.chat_id === chatID);
  }

  /** The artefacts of one chat, or of every chat, with all their versions. */
  listArtefacts(chatID?: string): SentRow[] {
    const isWanted = (artefact: ArtefactRow) => chatID === undefined || artefact.chat_id === chatID;
    const wantedIDs = new Set(
      this.list("artefact")
        .filter(isWanted)
        .map(artefact => artefact.id)
    );
    return [...this.rows.values()].filter(entry => {
      if (entry.table === "artefact") return wantedIDs.has(entry.row.id);
      return entry.table === "artefact_version" && wantedIDs.has(entry.row.artefact_id);
    });
  }

  findArtefact(artefactID: string): ArtefactRow {
    const artefact = this.list("artefact").find(row => row.id === artefactID);
    if (!artefact) throw new ApiError("unknown_artefact");
    return artefact;
  }

  findArtefactVersion(artefactID: string, position: number): ArtefactVersionRow {
    const version = this.list("artefact_version").find(row => row.artefact_id === artefactID && row.position === position);
    if (!version) throw new ApiError("unknown_artefact");
    return version;
  }

  private turnsAndSegments(chatID: string, page: PositionedRow[]): SentRow[] {
    const turnIDs = new Set(page.map(entry => entry.row.turn_id));
    const turns = [...this.rows.values()].filter(entry => entry.table === "turn" && turnIDs.has(entry.row.id));
    const segments = [...this.rows.values()].filter(entry => entry.table === "segment" && entry.row.chat_id === chatID);
    const subagents = this.chatSubagents(chatID).filter(entry => entry.table === "subagent" && turnIDs.has(entry.row.turn_id));
    return [...segments, ...turns, ...subagents];
  }

  changedSince(change: number, limit: number): { rows: SentRow[]; gone: Gone[]; change: number; more: boolean } {
    const newer = [...this.rows.values()].filter(entry => entry.row.change > change).sort((first, second) => first.row.change - second.row.change);
    const page = newer.slice(0, limit);
    const hasMore = newer.length > limit;
    const reached = hasMore ? (page.at(-1)?.row.change ?? change) : this.change;
    return { rows: page, gone: this.deleted.filter(chat => chat.change > change && chat.change <= reached), change: reached, more: hasMore };
  }

  private positionedRows(chatID: string): PositionedRow[] {
    return [...this.rows.values()].filter(isPositioned).filter(entry => entry.row.chat_id === chatID);
  }
}
