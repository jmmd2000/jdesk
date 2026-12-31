import type { Row } from "../../src/lib/generated/api.ts";
import type { NoteRow, OutsideSessionRow, TableRow } from "../../src/lib/messages/rows.ts";

// The rows as the helper sends them. A made-up row has the columns that the interface reads, and the rest are filled in here.

/** A row of any table. The last two tables are not in the helper yet. */
export type SentRow = Row | { table: "note"; row: NoteRow } | { table: "outside_session"; row: OutsideSessionRow };

/** The helper's types leave out the tables it doesn't have yet. */
export function asHelperRows(rows: SentRow[]): Row[] {
  return rows as Row[];
}

const noExtra = { extra: {} };
const chatColumns = { parent_chat_id: null, parent_turn_id: null, trace_whole: true, queue_held_reason: null, ...noExtra } as const;
const segmentColumns = {
  ...{ session_id: null, adapter_version: null, engine_version: null, next_line: 1, handover_pending: false, read_cursor: null, ended_at: null },
  ...noExtra,
};
const turnColumns = { position: 1, slept: false, stop_reason: null, cancel_step: null, plan: null, ended_at: null, ...noExtra };
const messageColumns = { agent_message_id: null, text_bytes: null, content_hash: null, ...noExtra };
const toolCallColumns = { input_preview: null, input_hash: null, output_preview: null, output_hash: null, attachments: [], ...noExtra };
const requestColumns = { request_id: 1, subagent_id: null, ...noExtra };

/** Fills in the columns that the interface doesn't read. */
// eslint-disable-next-line complexity -- one flat case for each table
export function completeRow(entry: TableRow): SentRow {
  switch (entry.table) {
    case "chat":
      return { table: "chat", row: { ...chatColumns, created_at: entry.row.last_activity_at, ...entry.row } };
    case "project":
      return { table: "project", row: { remote: null, ...noExtra, ...entry.row } };
    case "segment":
      return { table: "segment", row: { ...segmentColumns, ...entry.row, commands: entry.row.commands?.map(command => ({ ...command, input: command.input ?? null })) ?? null } };
    case "turn":
      // The helper has no turns that write a note yet.
      return { table: "turn", row: { ...turnColumns, ...entry.row, kind: entry.row.kind as "prompt" | "late" } };
    case "message":
      return { table: "message", row: { ...messageColumns, ...entry.row } };
    case "tool_call":
      return { table: "tool_call", row: { ...toolCallColumns, ...entry.row } };
    case "subagent":
      return { table: "subagent", row: { agent_session_id: null, ...noExtra, ...entry.row } };
    case "approval":
      return { table: "approval", row: { ...requestColumns, ...entry.row } };
    case "question":
      return { table: "question", row: { ...requestColumns, ...entry.row, options: entry.row.options } };
    case "artefact":
      return { table: "artefact", row: { ...noExtra, ...entry.row } };
    case "artefact_version":
      return { table: "artefact_version", row: { ...noExtra, ...entry.row } };
    case "layout":
    case "note":
    case "outside_session":
      return entry;
  }
}
