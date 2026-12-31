import { z } from "zod";

// The rows of the helper's tables, with the columns the interface reads. A column that is not listed is ignored.
// Times are UTC milliseconds.

/** The columns every row has. `change` is the helper-wide change number of the row's last write. */
const rowBase = z.object({ id: z.string(), change: z.number().int() });

const agent = z.enum(["claude", "codex", "antigravity"]);
export type Agent = z.infer<typeof agent>;

/** `state` and `agent` are worked out by the helper: what the chat is doing, and the agent of its newest segment. */
const chatRow = rowBase.extend({
  project_id: z.string().nullable(),
  folder: z.string(),
  title: z.string().nullable(),
  title_by_user: z.string().nullable(),
  origin: z.enum(["jdesk", "outside"]),
  archived_at: z.number().nullable(),
  last_error: z.string().nullable(),
  last_activity_at: z.number(),
  state: z.enum(["approval", "question", "working", "idle"]),
  agent: agent.nullable(),
});
export type ChatRow = z.infer<typeof chatRow>;

const projectRow = rowBase.extend({ name: z.string() });
export type ProjectRow = z.infer<typeof projectRow>;

const segmentRow = rowBase.extend({
  chat_id: z.string(),
  position: z.number().int(),
  agent,
  hidden: z.boolean(),
  started_at: z.number(),
});
export type SegmentRow = z.infer<typeof segmentRow>;

const turnRow = rowBase.extend({
  segment_id: z.string(),
  status: z.enum(["running", "ended", "cancelled", "cut_short", "failed"]),
  stalled: z.boolean(),
  error: z.string().nullable(),
  started_at: z.number(),
});
export type TurnRow = z.infer<typeof turnRow>;

const messageRow = rowBase.extend({
  turn_id: z.string(),
  chat_id: z.string(),
  position: z.number().int(),
  role: z.enum(["user", "agent", "thought", "handover"]),
  subagent_id: z.string().nullable(),
  text: z.string(),
  final: z.boolean(),
});
export type MessageRow = z.infer<typeof messageRow>;

/** `kind` and `status` are kept as the agent sent them, so an unknown value is allowed. */
const toolCallRow = rowBase.extend({
  turn_id: z.string(),
  chat_id: z.string(),
  position: z.number().int(),
  subagent_id: z.string().nullable(),
  kind: z.string(),
  title: z.string(),
  status: z.string(),
  locations: z.array(z.string()),
  long_running: z.boolean(),
  started_at: z.number(),
  ended_at: z.number().nullable(),
});
export type ToolCallRow = z.infer<typeof toolCallRow>;

/** A row on its way to the interface, with the table it belongs to. */
export const tableRow = z.discriminatedUnion("table", [
  z.object({ table: z.literal("chat"), row: chatRow }),
  z.object({ table: z.literal("project"), row: projectRow }),
  z.object({ table: z.literal("segment"), row: segmentRow }),
  z.object({ table: z.literal("turn"), row: turnRow }),
  z.object({ table: z.literal("message"), row: messageRow }),
  z.object({ table: z.literal("tool_call"), row: toolCallRow }),
]);
export type TableRow = z.infer<typeof tableRow>;

export const drawnTables: ReadonlySet<string> = new Set<TableRow["table"]>(["chat", "project", "segment", "turn", "message", "tool_call"]);

/** A row before its columns are checked. The helper also sends rows of tables the interface doesn't draw. */
export const uncheckedRow = z.object({ table: z.string(), row: z.unknown() });
