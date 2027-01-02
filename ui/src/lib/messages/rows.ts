import { z } from "zod";

// The rows of the helper's tables, with the columns the interface reads. A column that is not listed is ignored.
// Times are UTC milliseconds.

/** The columns every row has. `change` is the helper-wide change number of the row's last write. */
const rowColumns = z.object({ id: z.string(), change: z.number().int() });

export const agent = z.enum(["claude", "codex", "antigravity"]);
export type Agent = z.infer<typeof agent>;

/** The SHA-256 of a content file's bytes, which names it at the helper. */
const contentHash = z.string().regex(/^[0-9a-f]{64}$/);

/** An image or a file that goes with a message. */
export const attachment = z.object({ hash: contentHash, name: z.string(), mime_type: z.string(), size: z.number().int().nonnegative() });
export type Attachment = z.infer<typeof attachment>;

/** A message that waits in the helper. Its ID becomes the ID of the turn it starts. */
const queuedPrompt = z.object({ id: z.string(), text: z.string(), attachments: z.array(attachment), goes_in: z.boolean() });
export type QueuedPrompt = z.infer<typeof queuedPrompt>;

const turnStatus = z.enum(["running", "ended", "cancelled", "cut_short", "failed"]);

/**
 * What a chat has when another chat's agent started it, in a turn of that chat.
 * - `prompt`: what the parent asked. Its answer is the last reply of the child's first turn.
 * - `status`: how that first turn is going. `ended_at` is null while it runs.
 */
const childOrigin = z.object({ parent_chat_id: z.string(), parent_turn_id: z.string(), prompt: z.string(), status: turnStatus, started_at: z.number(), ended_at: z.number().nullable() });

/** `live` for a session that jdesk runs. A chat from outside jdesk is `read`, or `load` for an agent that can only load one. */
const segmentSource = z.enum(["live", "read", "load"]);

/**
 * The helper works out some columns that are not in its table:
 * - `state`: what the chat is doing. A chat whose child waits for an answer waits too.
 * - `agent` and `source`: those of its newest segment.
 * - `is_shared`: the chat is in the session that another program started it in, and both can add to it.
 * - `agents`: every agent that it used, each once, the newest first.
 * - `queue`: the messages that wait, in order. One with `goes_in` is with the agent, which takes it into the turn that runs. `queue_held` means they stay until they are sent by hand.
 * - `activity`: one line on what the chat is doing or did last.
 * - `turn_started_at`: when the running turn started.
 * - `child`: where a chat that another chat started comes from, and null for any other chat.
 *
 * `activity_change` puts the chats in order. A time can't, because a clock can jump back. Chats that another program runs can share a
 * number, and then `last_activity_at` puts them in order.
 * `generation` is in the table. It goes up when the chat is rebuilt or deleted, and the rows held of the chat are then out of date.
 */
const chatRow = rowColumns.extend({
  project_id: z.string().nullable(),
  folder: z.string(),
  title: z.string().nullable(),
  title_by_user: z.string().nullable(),
  origin: z.enum(["jdesk", "prepared", "outside"]),
  archived_at: z.number().nullable(),
  last_error: z.string().nullable(),
  last_activity_at: z.number(),
  activity_change: z.number().int(),
  seen_change: z.number().int(),
  model: z.string().nullable(),
  effort: z.string().nullable(),
  mode: z.string().nullable(),
  state: z.enum(["approval", "question", "starting", "working", "stopping", "idle"]),
  agent: agent.nullable(),
  agents: z.array(agent),
  source: segmentSource,
  is_shared: z.boolean(),
  queue: z.array(queuedPrompt),
  queue_held: z.boolean(),
  queue_held_reason: z.enum(["turn_failed", "cancelled", "start_failed", "agent_stopped", "open_elsewhere", "no_place"]).nullable(),
  activity: z.string().nullable(),
  turn_started_at: z.number().nullable(),
  child: childOrigin.nullable(),
  generation: z.number().int(),
});
export type ChatRow = z.infer<typeof chatRow>;
/** A chat that another chat started. */
export type ChildChat = ChatRow & { child: z.infer<typeof childOrigin> };

const projectRow = rowColumns.extend({ name: z.string(), path: z.string().nullable() });
export type ProjectRow = z.infer<typeof projectRow>;

/** A model, an effort level or a permission mode, as the agent offers it. */
const option = z.object({ value: z.string(), name: z.string() });
export type Option = z.infer<typeof option>;

/** What an agent's session offers. The agents name these options differently, and the helper gives each one the same name here. */
export const sessionOptions = z.object({ models: z.array(option), efforts: z.array(option), modes: z.array(option) });

/** A slash command as ACP gives it. `input` has a hint for what can follow the name. */
export const commandSource = z.enum(["user", "project", "plugin", "account", "skill", "agent"]);
export const slashCommand = z.object({ name: z.string(), description: z.string(), source: commandSource.default("agent"), input: z.object({ hint: z.string() }).nullish() });
export type SlashCommand = z.infer<typeof slashCommand>;

/** `options` and `commands` are null until the agent's session is open. `read_short` is true when the agent gave a history without its first message, and `messages_only` until the rest of a chat from outside is read. */
const segmentRow = rowColumns.extend({
  chat_id: z.string(),
  position: z.number().int(),
  agent,
  source: segmentSource,
  /** The session that this one started as a copy of. */
  fork_of: z.string().nullable(),
  read_short: z.boolean(),
  messages_only: z.boolean(),
  hidden: z.boolean(),
  options: sessionOptions.nullable(),
  commands: z.array(slashCommand).nullable(),
  started_at: z.number(),
});
export type SegmentRow = z.infer<typeof segmentRow>;

/**
 * A session that an agent lists and jdesk did not start.
 * - `updated_at`: when it last changed, as the agent says. `updated_after_load` is the same time just after jdesk loaded it, and null for an
 *   agent whose sessions are read.
 * - `chat_id`: the chat it became, and null until it is opened.
 * - `hidden`: true once its chat is deleted or the agent no longer lists it.
 */
const outsideSessionRow = rowColumns.extend({
  agent,
  project_id: z.string().nullable(),
  folder: z.string(),
  title: z.string().nullable(),
  updated_at: z.number(),
  updated_after_load: z.number().nullable(),
  chat_id: z.string().nullable(),
  hidden: z.boolean(),
});
export type OutsideSessionRow = z.infer<typeof outsideSessionRow>;

/**
 * `kind` is `prompt` for a message, `late` for a turn the agent started by itself, `answer` for one that a question's answer started, and
 * `summary` for one in which the agent wrote a summary, as an older version asked it to.
 */
const turnRow = rowColumns.extend({
  segment_id: z.string(),
  position: z.number().int(),
  kind: z.enum(["prompt", "late", "answer", "summary"]),
  status: turnStatus,
  stalled: z.boolean(),
  error: z.string().nullable(),
  started_at: z.number(),
});
export type TurnRow = z.infer<typeof turnRow>;

export const messageRole = z.enum(["user", "agent", "thought", "handover"]);

const messageRow = rowColumns.extend({
  turn_id: z.string(),
  chat_id: z.string(),
  position: z.number().int(),
  role: messageRole,
  subagent_id: z.string().nullable(),
  text: z.string(),
  attachments: z.array(attachment),
  final: z.boolean(),
});
export type MessageRow = z.infer<typeof messageRow>;

/** One file that a tool call changed. `diff_hash` names the content file with the change as a unified diff, and the counts are of its lines. */
const fileDiff = z.object({ path: z.string(), added: z.number().int().nonnegative(), removed: z.number().int().nonnegative(), diff_hash: contentHash });

/** `kind` and `status` are kept as the agent sent them, so an unknown value is allowed. `subagent_title` is the name of the subagent that made the call. */
const toolCallRow = rowColumns.extend({
  turn_id: z.string(),
  chat_id: z.string(),
  position: z.number().int(),
  agent_tool_id: z.string(),
  subagent_id: z.string().nullable(),
  subagent_title: z.string().nullable(),
  kind: z.string(),
  title: z.string(),
  status: z.string(),
  locations: z.array(z.string()),
  diffs: z.array(fileDiff),
  long_running: z.boolean(),
  has_text: z.boolean().optional(),
  started_at: z.number(),
  ended_at: z.number().nullable(),
});
export type ToolCallRow = z.infer<typeof toolCallRow>;

/**
 * A subagent that an agent started in its own session, however the agent reports it. The messages and calls with its ID are its own.
 * - `agent_tool_id`: the agent's own ID of the call that started it, when there is one.
 * - `state` and `stop_reason`: as sent. An idle one with no reason, or with `end_turn`, is done.
 * - `position`: where it started in the chat.
 * - `prompt_start` and `answer_start`: how what it was asked and its answer begin, for a subagent whose messages are not loaded.
 */
const subagentRow = rowColumns.extend({
  chat_id: z.string(),
  turn_id: z.string(),
  agent_tool_id: z.string().nullable(),
  parent_subagent_id: z.string().nullable(),
  title: z.string().nullable(),
  kind: z.string().nullable(),
  model: z.string().nullable(),
  effort: z.string().nullable(),
  state: z.string(),
  stop_reason: z.string().nullable(),
  position: z.number().int().nullable(),
  prompt_start: z.string().nullable(),
  answer_start: z.string().nullable(),
  started_at: z.number(),
  ended_at: z.number().nullable(),
});
export type SubagentRow = z.infer<typeof subagentRow>;

/**
 * A summary of a chat. `raw` is the whole of what the model wrote, with each secret replaced by the helper. `readSummary` finds its sections.
 * - `model`: null for one that the chat's own agent wrote in a turn, and for an agent's own default.
 * - `parts`: more than 1 for a chat that was too long to be read at once.
 */
const summaryRow = rowColumns.extend({
  chat_id: z.string(),
  project_id: z.string().nullable(),
  agent,
  model: z.string().nullable(),
  parts: z.number().int().positive(),
  raw: z.string(),
  written_at: z.number(),
});
export type SummaryRow = z.infer<typeof summaryRow>;

/** What an approval and a question share. `subagent_title` is the name of the subagent that asks. */
const requestColumns = rowColumns.extend({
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
const approvalRow = requestColumns.extend({
  kind: z.string(),
  title: z.string(),
  command: z.string().nullable(),
  locations: z.array(z.string()),
  options: z.array(approvalOption),
  answer: z.string().nullable(),
  /** `allowed_by` is there when the helper allowed the call by itself. */
  extra: z.object({ allowed_by: z.string().optional() }),
});
export type ApprovalRow = z.infer<typeof approvalRow>;

/** An answer to a question, in the shape ACP gives it. */
const questionAnswer = z.discriminatedUnion("action", [z.object({ action: z.literal("accept"), content: z.record(z.string(), z.json()) }), z.object({ action: z.literal("decline") })]);
export type QuestionAnswer = z.infer<typeof questionAnswer>;

/** `options` is the form's JSON schema. `readForm` checks it. */
const questionRow = requestColumns.extend({
  message: z.string(),
  options: z.json(),
  answer: z.union([questionAnswer, z.literal("cancelled")]).nullable(),
});
export type QuestionRow = z.infer<typeof questionRow>;

const savedDock = z.object({ is_open: z.boolean(), panels: z.array(z.string()), width: z.number().nullable().default(null) });

/** Where the panels are. The names are not checked here, because another version of the interface can have other panels. `readLayout` does that. */
const savedLayout = z.object({
  docks: z.object({ left: savedDock, right: savedDock, bottom: savedDock }),
  folded: z.array(z.string()),
  hidden: z.array(z.string()),
  /** The projects that were given a place in the chat list, in order. */
  projects: z.array(z.string()),
  /** The width of an open artefact. Null for the width it starts with. */
  artefact_width: z.number().nullable(),
});
export type SavedLayout = z.infer<typeof savedLayout>;

/** The helper keeps one layout, so there is one row. */
export const layoutRow = rowColumns.extend({ layout: savedLayout });
export type LayoutRow = z.infer<typeof layoutRow>;

/** What the user filled in on a page, by the names that the page gave. */
export const answers = z.record(z.string(), z.union([z.string(), z.number(), z.boolean(), z.array(z.string())]));
export type Answers = z.infer<typeof answers>;

/**
 * A file that an agent made to be looked at. `path` is its path in the chat's artefacts folder. A kind that is not known here counts as `other`.
 * The columns from `scripts_allowed` on are for a page only. `answers` are the last ones that the user gave on it, and `sent_answers` the last ones that
 * went to the chat.
 */
const artefactRow = rowColumns.extend({
  chat_id: z.string(),
  path: z.string(),
  kind: z.enum(["markdown", "image", "text", "html", "other"]).catch("other"),
  created_at: z.number(),
  scripts_allowed: z.boolean(),
  answers: answers.nullable(),
  sent_answers: answers.nullable(),
});
export type ArtefactRow = z.infer<typeof artefactRow>;

/** `position` counts an artefact's versions from 1. `turn_id` is the turn that ran when the file changed, and null when none did. */
const artefactVersionRow = rowColumns.extend({
  artefact_id: z.string(),
  turn_id: z.string().nullable(),
  position: z.number().int(),
  content_hash: contentHash,
  size: z.number().int().nonnegative(),
  seen_at: z.number(),
});
export type ArtefactVersionRow = z.infer<typeof artefactVersionRow>;

/** A row on its way to the interface, with the table it belongs to. */
export const tableRow = z.discriminatedUnion("table", [
  z.object({ table: z.literal("chat"), row: chatRow }),
  z.object({ table: z.literal("project"), row: projectRow }),
  z.object({ table: z.literal("outside_session"), row: outsideSessionRow }),
  z.object({ table: z.literal("segment"), row: segmentRow }),
  z.object({ table: z.literal("turn"), row: turnRow }),
  z.object({ table: z.literal("message"), row: messageRow }),
  z.object({ table: z.literal("tool_call"), row: toolCallRow }),
  z.object({ table: z.literal("subagent"), row: subagentRow }),
  z.object({ table: z.literal("summary"), row: summaryRow }),
  z.object({ table: z.literal("approval"), row: approvalRow }),
  z.object({ table: z.literal("question"), row: questionRow }),
  z.object({ table: z.literal("layout"), row: layoutRow }),
  z.object({ table: z.literal("artefact"), row: artefactRow }),
  z.object({ table: z.literal("artefact_version"), row: artefactVersionRow }),
]);
export type TableRow = z.infer<typeof tableRow>;

export const drawnTables: ReadonlySet<string> = new Set<TableRow["table"]>([
  ...(["chat", "project", "outside_session", "segment", "turn", "message", "tool_call", "subagent", "summary"] as const),
  ...(["approval", "question", "layout", "artefact", "artefact_version"] as const),
]);

/** A row before its columns are checked. The helper also sends rows of tables the interface doesn't draw. */
export const uncheckedRow = z.object({ table: z.string(), row: z.unknown() });
