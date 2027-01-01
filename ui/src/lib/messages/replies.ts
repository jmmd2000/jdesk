import { z } from "zod";
import { goneMessage } from "./notifications";
import { agent, layoutRow, messageRole, sessionOptions, slashCommand, uncheckedRow } from "./rows";

// The helper's replies to requests. Every read carries the change number of the snapshot it was made from.

/** `version` is the helper's own. `run_id` is new each time the helper starts. `methods` names every method it answers. */
export const helloReply = z.object({ version: z.string(), run_id: z.string(), change: z.number().int(), methods: z.array(z.string()) });

/** A page of `chat` and `project` rows, archived chats included, with the newest summary of each chat, the approvals and questions that wait for an answer, and the sessions from outside jdesk. `next` is the cursor of the next page, and null on the last one. */
export const chatsListReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  next: z.string().nullable(),
});

/** A page of one chat's rows, with their turns, subagents and segments. `before` is the position to ask for next, and null once the first row is in. */
export const chatHistoryReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  before: z.number().int().nullable(),
});

/** `change` is the number the page reaches. `gone` names the chats that were deleted meanwhile. */
export const changesSinceReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  gone: z.array(goneMessage),
  more: z.boolean(),
});

/**
 * One part of a chat, whole:
 * - `chat.changes`: every tool call that changed a file, with its turn and the chat's segments.
 * - `chat.artefacts`: every artefact with all its versions.
 * - `chat.subagents`: every subagent, without its messages and calls.
 */
export const chatPartReply = z.object({ change: z.number().int(), rows: z.array(uncheckedRow) });

/** A page of the artefacts of every chat, each with all its versions. `next` is the cursor of the next page, and null on the last one. */
export const artefactsListReply = z.object({ change: z.number().int(), rows: z.array(uncheckedRow), next: z.string().nullable() });

/** Where the helper serves a page an agent made, on its second port. The address works once. */
export const artefactOpenReply = z.object({ address: z.url({ protocol: /^https?$/ }) });

/** Null until a layout is saved. */
export const layoutGetReply = z.object({ layout: layoutRow.nullable() });

/**
 * One meter of a plan, as the vendor reports it. A pool with no meter, such as Codex's credits, is one row with an empty `meter`.
 * - `window`: how long the meter runs, as an ISO 8601 duration such as `PT5H`.
 * - `state`: the pool's state, as sent, such as `available`, `exhausted` or `unavailable`.
 * - `seen_at`: when the vendor reported it.
 */
const quotaMeter = z.object({
  agent,
  pool: z.string(),
  meter: z.string(),
  label: z.string(),
  window: z.string().nullable(),
  used_percent: z.number().nullable(),
  resets_at: z.number().nullable(),
  state: z.string().nullable(),
  seen_at: z.number(),
});
export type QuotaMeter = z.infer<typeof quotaMeter>;

/** The tokens of one agent over a whole chat. `input` counts what was read for the first time, and `cached` what came from the cache. */
const agentTokens = z.object({ agent, input: z.number().int(), cached: z.number().int(), output: z.number().int() });

/** The context figures are of the newest turn, and null before the first one ends. */
const chatUsage = z.object({ context_used: z.number().int().nullable(), context_size: z.number().int().nullable(), tokens: z.array(agentTokens) });
export type ChatUsage = z.infer<typeof chatUsage>;

/** `chat` is null when no chat was asked for. */
export const usageGetReply = z.object({ quota: z.array(quotaMeter), chat: chatUsage.nullable() });
export type Usage = z.infer<typeof usageGetReply>;

/** The reply to a request that only does something. */
export const doneReply = z.object({});

/** `closable` names the program that has a chat's session open, when it can be closed. */
export const holderReply = z.object({ closable: z.string().nullable() });

/**
 * What a handover would send to the other agent: the chat's summary and its recent turns. `text` is exact, with each secret already replaced
 * by `[secret hidden]`. `hidden_count` says how many were. `preview_id` stands for this text, so a yes can't cover another one.
 */
export const chatPreviewHandoverReply = z.object({ text: z.string(), hidden_count: z.number().int().nonnegative(), preview_id: z.string() });
export type HandoverPreview = z.infer<typeof chatPreviewHandoverReply>;

/**
 * A message that has the words looked for.
 * - `position`: the message's own, so the chat can be loaded as far as it.
 * - `agent`: the one its part of the chat ran in.
 * - `subagent_id`: the subagent whose message it is.
 * - `snippet`: the words around the match, in pieces. The pieces that match are marked.
 */
const searchHit = z.object({
  message_id: z.string(),
  position: z.number().int(),
  role: messageRole,
  agent,
  subagent_id: z.string().nullable(),
  at: z.number(),
  snippet: z.array(z.object({ text: z.string(), is_match: z.boolean() })),
});
export type SearchHit = z.infer<typeof searchHit>;

/** A chat with a match. `count` is how many of its messages match, and `hit` is the one that fits best. */
const searchResult = z.object({ chat_id: z.string(), count: z.number().int(), hit: searchHit });
export type SearchResult = z.infer<typeof searchResult>;

/** The chats whose text matches, the newest hit first. `total` counts those that the limit left out too. */
export const searchFindReply = z.object({ results: z.array(searchResult), total: z.number().int() });
export type FoundText = z.infer<typeof searchFindReply>;

/** The agents that could not be asked for their sessions. */
export const outsideRefreshReply = z.object({ failed: z.array(agent) });

/** The chat that a session from outside jdesk became. Its rows go out before the reply. */
export const outsideReadReply = z.object({ chat_id: z.string() });

export const chatStartReply = z.object({ chat_id: z.string() });

/** Why an agent can't be started. The commands are to run in a terminal. */
const agentProblem = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("not_installed"), install_command: z.string() }),
  /** `needed_version` is the oldest one that works. */
  z.object({ kind: z.literal("too_old"), needed_version: z.string(), update_command: z.string() }),
  z.object({ kind: z.literal("no_node") }),
  z.object({ kind: z.literal("no_adapter") }),
]);

/**
 * `options` and `commands` are what the agent offered in its last session, with empty lists before the first one. `model`, `effort` and `mode`
 * are the ones a new chat gets.
 */
const agentChoice = z.object({
  agent,
  is_available: z.boolean(),
  problem: agentProblem.nullable(),
  /** The name of the plan that the agent's account is on. */
  plan: z.string().nullable(),
  version: z.string().nullable(),
  /** The version that jdesk was tested with, when the installed one is newer. */
  tested_version: z.string().nullable(),
  /** Whether its stored sign-in worked when it was last used. Null when it has not been used yet. */
  is_signed_in: z.boolean().nullable(),
  /** What signs it in, in a terminal. */
  sign_in_command: z.string().nullable(),
  options: sessionOptions,
  commands: z.array(slashCommand),
  model: z.string().nullable(),
  effort: z.string().nullable(),
  mode: z.string().nullable(),
});
export type AgentChoice = z.infer<typeof agentChoice>;

export const agentsListReply = z.object({ agents: z.array(agentChoice) });

/** Something a folder makes an agent run without asking. `file` is where the folder says so. */
const folderRun = z.object({ kind: z.enum(["hook", "mcp_server"]), runs: z.string(), file: z.string() });

/** `folder` is the full path. `listed` stands for the exact list, so a yes can't cover one that changed since. */
export const folderInspectReply = z.object({ folder: z.string(), runs: z.array(folderRun), listed: z.string() });
export type FolderInspection = z.infer<typeof folderInspectReply>;

/** Paths from the folder, with `/` between their parts. `more` means the folder has too many files to list them all. */
export const folderFilesReply = z.object({ files: z.array(z.string()), more: z.boolean() });
export type FolderFiles = z.infer<typeof folderFilesReply>;

/** A variable of a command, or a header of an address. `value` is null for a secret, whose text the helper never sends. */
const serverValue = z.object({ name: z.string(), value: z.string().nullable(), is_secret: z.boolean() });
export type ServerValue = z.infer<typeof serverValue>;

/** An MCP server on the user's own list, which each agent without it gets when a chat starts. */
const mcpServer = z.object({
  id: z.string(),
  name: z.string(),
  is_on: z.boolean(),
  connection: z.discriminatedUnion("kind", [
    z.object({ kind: z.literal("command"), command: z.string(), arguments: z.array(z.string()), variables: z.array(serverValue) }),
    z.object({ kind: z.literal("http"), address: z.string(), headers: z.array(serverValue) }),
  ]),
});
export type McpServer = z.infer<typeof mcpServer>;

/**
 * An MCP server that a chat's agent started with, or that the chat has called.
 * - `origin`: null for one that is known only by its calls.
 * - `state`: null when the agent has told nothing of it.
 * - `tools`: only the ones that the chat has called, the most used first.
 * - `turns`: only the ones that called it, counted from 1.
 */
const chatServer = z.object({
  name: z.string(),
  origin: z.enum(["agent", "jdesk"]).nullable(),
  state: z.enum(["failed", "needs_sign_in"]).nullable(),
  tools: z.array(z.object({ name: z.string(), calls: z.number().int().positive() })),
  turns: z.array(z.object({ turn: z.number().int().positive(), calls: z.number().int().positive() })),
});
export type ChatServer = z.infer<typeof chatServer>;

/** `turns` counts every turn of the chat. */
export const chatServersReply = z.object({ servers: z.array(chatServer), turns: z.number().int().nonnegative() });
export type ChatServers = z.infer<typeof chatServersReply>;

export const serversListReply = z.object({ servers: z.array(mcpServer) });

/**
 * An MCP server in the agents' own configs. Two of one name are two rows when their addresses or commands differ.
 * - `listed_id`: the ID of the same server on jdesk's own list, or null when it is not there.
 * - `sharing`: `on` or `off` for one that can be switched on for every agent, or else why it can't be.
 */
const foundServer = z.object({
  name: z.string(),
  agents: z.array(agent),
  listed_id: z.string().nullable(),
  sharing: z.enum(["on", "off", "not_needed", "name_taken", "needs_sign_in", "missing_variable", "unsupported"]),
  has_token: z.boolean(),
});
export type FoundServer = z.infer<typeof foundServer>;

export const serversFoundReply = z.object({ servers: z.array(foundServer) });

/** The image of each server that has one, by the server's name. */
const serverImage = z.object({ server: z.string(), hash: z.string() });
export type ServerImage = z.infer<typeof serverImage>;

export const serversImagesReply = z.object({ images: z.array(serverImage) });

/** How a new chat starts. A null model is the one of the last chat, and a null effort level the one that its agent used last. */
const newChatSettings = z.object({
  model: z.object({ agent, model: z.string().nullable() }).nullable(),
  effort: z.string().nullable(),
  mode: z.enum(["ask", "edits", "auto", "full", "plan"]),
});
export type NewChatSettings = z.infer<typeof newChatSettings>;

/** The news of a chat that becomes a Windows alert. */
const alertSettings = z.object({ needs_answer: z.boolean(), finished: z.boolean(), failed: z.boolean() });
export type AlertSettings = z.infer<typeof alertSettings>;

/**
 * - `is_on`: false when no summary is written, shown or sent.
 * - `model`: writes them, so the text of a chat goes to it.
 * - `is_automatic`: a chat is summed up when it goes to sleep.
 */
const summarySettings = z.object({ is_on: z.boolean(), model: z.object({ agent, model: z.string().nullable() }), is_automatic: z.boolean() });
export type SummarySettings = z.infer<typeof summarySettings>;

/** `keep_awake` keeps the PC awake while a chat works. `read_older_chats` is null until the user has turned it on or off, and it counts as on then. */
const settings = z.object({
  new_chat: newChatSettings,
  summaries: summarySettings,
  backup: z.object({ is_on: z.boolean() }),
  idle_minutes: z.number().nullable(),
  live_limit: z.number().nullable(),
  read_older_chats: z.boolean().nullable(),
  subagents_in_other_agents: z.boolean().nullable(),
  keep_awake: z.boolean(),
  alerts: alertSettings,
});
export type Settings = z.infer<typeof settings>;

/** The summaries that are asked for, with the one that is written now first, and the ones that were not written. */
export const summaryWorkReply = z.object({
  chats: z.array(z.object({ chat_id: z.string(), asked_at: z.number() })),
  failed: z.array(z.object({ chat_id: z.string(), reason: z.string() })),
});
export type SummaryWork = z.infer<typeof summaryWorkReply>;

/**
 * The summary of a project, made from the newest summary of each of its chats. `decided` and `left` are the chats' own words, and are empty
 * for a chat with none.
 */
const projectSummary = z.object({
  id: z.string(),
  project_id: z.string(),
  done: z.string(),
  chats: z.array(z.object({ chat_id: z.string(), summary_id: z.string(), decided: z.string(), left: z.string() })),
  agent,
  model: z.string().nullable(),
  written_at: z.number(),
});

/** `uncovered_chats` counts the chats with turns that the summary doesn't cover. `asked_at` is set while a new one is made. */
export const projectSummaryReply = z.object({
  summary: projectSummary.nullable(),
  uncovered_chats: z.number().int(),
  asked_at: z.number().nullable(),
  problem: z.string().nullable(),
});
export type ProjectSummaryState = z.infer<typeof projectSummaryReply>;

/** What an update takes: the chats that are summed up first, and the turns of the summary model. */
export const projectUpdateCostReply = z.object({ chats: z.number().int(), turns: z.number().int() });
export type UpdateCost = z.infer<typeof projectUpdateCostReply>;

/** A limit that counts now. `variable` names the environment variable that sets it, whatever the settings say. */
const limit = z.object({ value: z.number(), variable: z.string().nullable() });
export type Limit = z.infer<typeof limit>;

/**
 * - `variable`: the environment variable that sets the folder, if one does.
 * - `is_there`: false when the folder is missing or its drive is gone. `free_bytes` is null then.
 * - `failed_at`: set when the last backup failed. `problem` says why, unless that was before the helper's last start.
 */
const backupState = z.object({
  folder: z.string(),
  is_elsewhere: z.boolean(),
  variable: z.string().nullable(),
  is_there: z.boolean(),
  bytes: z.number(),
  free_bytes: z.number().nullable(),
  last_at: z.number().nullable(),
  failed_at: z.number().nullable(),
  problem: z.string().nullable(),
  is_running: z.boolean(),
});
export type BackupState = z.infer<typeof backupState>;

/** How many of the chats from outside are read. It is null until the agents have been asked for them. */
const olderChats = z.object({ done: z.number().int(), total: z.number().int() }).nullable();

/** The folder that is no longer used, or null when it is the same one. */
export const backupSetFolderReply = z.object({ old_folder: z.string().nullable() });

/** The other Windows accounts that can open the backup folder, or null when that can't be told. */
export const backupAccessReply = z.object({ others: z.array(z.string()).nullable() });

/** Whether jdesk keeps running with no window open, as Windows has it. `problem` says why that doesn't work. */
export const backgroundReply = z.object({ is_on: z.boolean(), problem: z.string().nullable() });
export type Background = z.infer<typeof backgroundReply>;

export const settingsGetReply = z.object({ settings, idle_minutes: limit, live_limit: limit, older_chats: olderChats, backup: backupState });
export type SavedSettings = z.infer<typeof settingsGetReply>;

/** The reply to `POST /content`, which is not a message on the socket. */
export const contentReply = z.object({ hash: z.string() });

/**
 * What one agent works with, read from its own files and from jdesk's list of servers.
 * - `instructions`: the agent's own file. `differs` means its text is not the same as the first agent's.
 * - `servers`: `from` is `agent` for a server in the agent's own config, and `jdesk` for one that jdesk hands over when a chat starts.
 *   `has_token` is true when a token goes with it.
 */
const agentSetup = z.object({
  agent,
  instructions: z.object({ path: z.string(), state: z.enum(["ok", "differs", "missing"]) }),
  skills: z.array(z.string()),
  servers: z.array(z.object({ name: z.string(), from: z.enum(["agent", "jdesk"]), has_token: z.boolean() })),
});
export type AgentSetup = z.infer<typeof agentSetup>;

/** The set-up of each agent that is installed. */
export const setupGetReply = z.object({ agents: z.array(agentSetup) });

/** A text about this jdesk with its logs, for someone who looks into a problem. */
export const reportGetReply = z.object({ text: z.string() });
