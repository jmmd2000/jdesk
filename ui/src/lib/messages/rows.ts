import { z } from "zod";

// The rows of the helper's tables, with the columns the interface reads. A column that is not listed is ignored.
// Times are UTC milliseconds.

/** The columns every row has. `change` is the helper-wide change number of the row's last write. */
const rowBase = z.object({ id: z.string(), change: z.number().int() });

export const agent = z.enum(["claude", "codex", "antigravity"]);
export type Agent = z.infer<typeof agent>;

/** An image or a file that goes with a message. `hash` is the SHA-256 of its bytes, and names it at the helper. */
const attachment = z.object({ hash: z.string().regex(/^[0-9a-f]{64}$/), name: z.string(), mime_type: z.string(), size: z.number().int().nonnegative() });
export type Attachment = z.infer<typeof attachment>;

/** A message that waits in the helper. Its ID becomes the ID of the turn it starts. */
const queuedPrompt = z.object({ id: z.string(), text: z.string(), attachments: z.array(attachment) });
export type QueuedPrompt = z.infer<typeof queuedPrompt>;

/**
 * The helper works out some columns that are not in its table:
 * - `state`: what the chat is doing.
 * - `agent`: the agent of its newest segment.
 * - `queue`: the messages that wait, in order. `queue_held` means they stay until they are sent by hand.
 * - `activity`: one line on what the chat is doing or did last.
 * - `turn_started_at`: when the running turn started.
 */
const chatRow = rowBase.extend({
  project_id: z.string().nullable(),
  folder: z.string(),
  title: z.string().nullable(),
  title_by_user: z.string().nullable(),
  origin: z.enum(["jdesk", "outside"]),
  archived_at: z.number().nullable(),
  last_error: z.string().nullable(),
  last_activity_at: z.number(),
  seen_change: z.number().int(),
  model: z.string().nullable(),
  effort: z.string().nullable(),
  mode: z.string().nullable(),
  state: z.enum(["approval", "question", "working", "stopping", "idle"]),
  agent: agent.nullable(),
  queue: z.array(queuedPrompt),
  queue_held: z.boolean(),
  activity: z.string().nullable(),
  turn_started_at: z.number().nullable(),
});
export type ChatRow = z.infer<typeof chatRow>;

const projectRow = rowBase.extend({ name: z.string(), path: z.string().nullable() });
export type ProjectRow = z.infer<typeof projectRow>;

/** A model, an effort level or a permission mode, as the agent offers it. */
const option = z.object({ value: z.string(), name: z.string() });
export type Option = z.infer<typeof option>;

/** What an agent's session offers. The agents name these options differently, and the helper gives each one the same name here. */
export const sessionOptions = z.object({ models: z.array(option), efforts: z.array(option), modes: z.array(option) });
export type SessionOptions = z.infer<typeof sessionOptions>;

/** A slash command as ACP gives it. `input` has a hint for what can follow the name. */
export const slashCommand = z.object({ name: z.string(), description: z.string(), input: z.object({ hint: z.string() }).nullish() });
export type SlashCommand = z.infer<typeof slashCommand>;

/** `options` and `commands` are null until the agent's session is open. */
const segmentRow = rowBase.extend({
  chat_id: z.string(),
  position: z.number().int(),
  agent,
  hidden: z.boolean(),
  options: sessionOptions.nullable(),
  commands: z.array(slashCommand).nullable(),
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
  attachments: z.array(attachment),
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

/** What an approval and a question share. `subagent_title` is the name of the subagent that asks. */
const requestRow = rowBase.extend({
  turn_id: z.string(),
  chat_id: z.string(),
  position: z.number().int(),
  tool_call_id: z.string().nullable(),
  subagent_title: z.string().nullable(),
  asked_at: z.number(),
  answered_at: z.number().nullable(),
});

/** One way to answer an approval, as the agent sent it. An unknown `kind` is allowed. */
const approvalOption = z.object({ optionId: z.string(), name: z.string(), kind: z.string() });
export type ApprovalOption = z.infer<typeof approvalOption>;

/** `kind`, `title`, `command` and `locations` come from the tool call it is for. `answer` is an option's ID, or "cancelled". */
const approvalRow = requestRow.extend({
  kind: z.string(),
  title: z.string(),
  command: z.string().nullable(),
  locations: z.array(z.string()),
  options: z.array(approvalOption),
  answer: z.string().nullable(),
});
export type ApprovalRow = z.infer<typeof approvalRow>;

/** An answer to a question, in the shape ACP gives it. */
const questionAnswer = z.discriminatedUnion("action", [z.object({ action: z.literal("accept"), content: z.record(z.string(), z.unknown()) }), z.object({ action: z.literal("decline") })]);
export type QuestionAnswer = z.infer<typeof questionAnswer>;

/** `options` is the form's JSON schema. `readForm` checks it. */
const questionRow = requestRow.extend({
  message: z.string(),
  options: z.unknown(),
  answer: z.union([questionAnswer, z.literal("cancelled")]).nullable(),
});
export type QuestionRow = z.infer<typeof questionRow>;

/** A row on its way to the interface, with the table it belongs to. */
export const tableRow = z.discriminatedUnion("table", [
  z.object({ table: z.literal("chat"), row: chatRow }),
  z.object({ table: z.literal("project"), row: projectRow }),
  z.object({ table: z.literal("segment"), row: segmentRow }),
  z.object({ table: z.literal("turn"), row: turnRow }),
  z.object({ table: z.literal("message"), row: messageRow }),
  z.object({ table: z.literal("tool_call"), row: toolCallRow }),
  z.object({ table: z.literal("approval"), row: approvalRow }),
  z.object({ table: z.literal("question"), row: questionRow }),
]);
export type TableRow = z.infer<typeof tableRow>;

export const drawnTables: ReadonlySet<string> = new Set<TableRow["table"]>(["chat", "project", "segment", "turn", "message", "tool_call", "approval", "question"]);

/** A row before its columns are checked. The helper also sends rows of tables the interface doesn't draw. */
export const uncheckedRow = z.object({ table: z.string(), row: z.unknown() });
