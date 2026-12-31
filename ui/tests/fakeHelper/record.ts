import type { ChatRow, MessageRow, ProjectRow, SegmentRow, TableRow, ToolCallRow, TurnRow } from "../../src/lib/messages/rows.ts";

type PositionedRow = Extract<TableRow, { table: "message" | "tool_call" }>;
type Columns<Row> = Omit<Row, "change">;

export interface HistoryPage {
  rows: TableRow[];
  before: number | null;
}

/** The fake helper's tables, in memory. Each write raises the change number, as in the real helper. */
export class FakeRecord {
  private readonly rows = new Map<string, TableRow>();
  change = 0;

  /** Adds a row or replaces it, and returns it as it goes over the connection. */
  save(
    entry:
      | { table: "chat"; row: Columns<ChatRow> }
      | { table: "project"; row: Columns<ProjectRow> }
      | { table: "segment"; row: Columns<SegmentRow> }
      | { table: "turn"; row: Columns<TurnRow> }
      | { table: "message"; row: Columns<MessageRow> }
      | { table: "tool_call"; row: Columns<ToolCallRow> }
  ): TableRow {
    this.change += 1;
    const saved = { table: entry.table, row: { ...entry.row, change: this.change } } as TableRow;
    this.rows.set(`${entry.table} ${entry.row.id}`, saved);
    return saved;
  }

  listChats(): TableRow[] {
    return [...this.rows.values()].filter(entry => entry.table === "chat" || entry.table === "project");
  }

  hasChat(chatID: string): boolean {
    return this.rows.has(`chat ${chatID}`);
  }

  /** The newest rows before a position, with their turns and segments. */
  historyPage(chatID: string, before: number | null, limit: number): HistoryPage {
    const earlier = [...this.rows.values()]
      .filter((entry): entry is PositionedRow => entry.table === "message" || entry.table === "tool_call")
      .filter(entry => entry.row.chat_id === chatID && (before === null || entry.row.position < before))
      .sort((first, second) => second.row.position - first.row.position);
    const page = earlier.slice(0, limit);
    const turnIDs = new Set(page.map(entry => entry.row.turn_id));
    const turns = [...this.rows.values()].filter(entry => entry.table === "turn" && turnIDs.has(entry.row.id));
    const segments = [...this.rows.values()].filter(entry => entry.table === "segment" && entry.row.chat_id === chatID);
    return { rows: [...segments, ...turns, ...page], before: earlier.length > limit ? (page.at(-1)?.row.position ?? null) : null };
  }

  changedSince(change: number, limit: number): { rows: TableRow[]; change: number; more: boolean } {
    const newer = [...this.rows.values()].filter(entry => entry.row.change > change).sort((first, second) => first.row.change - second.row.change);
    const page = newer.slice(0, limit);
    const hasMore = newer.length > limit;
    return { rows: page, change: hasMore ? (page.at(-1)?.row.change ?? change) : this.change, more: hasMore };
  }
}
