// Generated from the Rust types by `pnpm types`. Do not edit.
/* eslint-disable max-lines -- it has every type of the API */

export const API_VERSION = 8;

/** Each method's parameters and the `result` of its reply. */
export interface Methods {
  hello: { params: HelloParams; result: HelloReply };
  "chats.list": { params: ChatsListParams; result: ChatsListReply };
  "chat.history": { params: ChatHistoryParams; result: ChatHistoryReply };
  "chat.changes": { params: ChatChangesParams; result: ChatRowsReply };
  "chat.subagents": { params: ChatSubagentsParams; result: ChatRowsReply };
  "chat.artefacts": { params: ChatArtefactsParams; result: ChatRowsReply };
  "artefacts.list": { params: ArtefactsListParams; result: ArtefactsListReply };
  "artefact.open": { params: ArtefactOpenParams; result: ArtefactOpenReply };
  "artefact.setScripts": { params: ArtefactSetScriptsParams; result: Done };
  "artefact.saveAnswers": { params: ArtefactSaveAnswersParams; result: Done };
  "changes.since": { params: ChangesSinceParams; result: ChangesSinceReply };
  "usage.get": { params: UsageGetParams; result: UsageGetReply };
  "search.find": { params: SearchFindParams; result: SearchFindReply };
  "layout.get": { params: LayoutGetParams; result: LayoutGetReply };
  "layout.set": { params: LayoutSetParams; result: Done };
  "agents.list": { params: AgentsListParams; result: AgentsListReply };
  "folder.inspect": { params: FolderInspectParams; result: FolderInspectReply };
  "folder.trust": { params: FolderTrustParams; result: Done };
  "folder.files": { params: FolderFilesParams; result: FolderFilesReply };
  "chat.prepare": { params: ChatPrepareParams; result: Done };
  "chat.start": { params: ChatStartParams; result: ChatStartReply };
  "chat.wake": { params: ChatWakeParams; result: Done };
  "chat.prompt": { params: ChatPromptParams; result: Done };
  "chat.removePrompt": { params: ChatRemovePromptParams; result: Done };
  "chat.releaseQueue": { params: ChatReleaseQueueParams; result: Done };
  "chat.cancel": { params: ChatCancelParams; result: Done };
  "chat.setOption": { params: ChatSetOptionParams; result: Done };
  "chat.previewHandover": { params: ChatPreviewHandoverParams; result: HandoverPreview };
  "chat.handover": { params: ChatHandoverParams; result: Done };
  "chat.seen": { params: ChatSeenParams; result: Done };
  "chat.rename": { params: ChatRenameParams; result: Done };
  "chat.archive": { params: ChatArchiveParams; result: Done };
  "chat.delete": { params: ChatDeleteParams; result: Done };
  "approval.answer": { params: ApprovalAnswerParams; result: Done };
  "question.answer": { params: QuestionAnswerParams; result: Done };
  "summary.write": { params: SummaryWriteParams; result: Done };
  "summary.work": { params: SummaryWorkParams; result: SummaryWorkReply };
  "project.summary": { params: ProjectSummaryParams; result: ProjectSummaryReply };
  "project.updateCost": { params: ProjectUpdateCostParams; result: ProjectUpdateCostReply };
  "project.updateSummary": { params: ProjectUpdateSummaryParams; result: Done };
  "outside.refresh": { params: OutsideRefreshParams; result: OutsideRefreshReply };
  "outside.read": { params: OutsideReadParams; result: OutsideReadReply };
  "outside.follow": { params: OutsideFollowParams; result: Done };
  "outside.fork": { params: OutsideForkParams; result: Done };
  "outside.holder": { params: OutsideHolderParams; result: OutsideHolderReply };
  "outside.close": { params: OutsideCloseParams; result: Done };
  "outside.archive": { params: OutsideArchiveParams; result: Done };
  "chat.servers": { params: ChatServersParams; result: ChatServersReply };
  "servers.list": { params: ServersListParams; result: ServersListReply };
  "servers.save": { params: ServersSaveParams; result: Done };
  "servers.remove": { params: ServersRemoveParams; result: Done };
  "servers.found": { params: ServersFoundParams; result: ServersFoundReply };
  "servers.share": { params: ServersShareParams; result: Done };
  "servers.images": { params: ServersImagesParams; result: ServersImagesReply };
  "servers.setImage": { params: ServersSetImageParams; result: Done };
  "settings.get": { params: SettingsGetParams; result: SettingsGetReply };
  "settings.set": { params: SettingsSetParams; result: Done };
  "backup.setFolder": { params: BackupSetFolderParams; result: BackupSetFolderReply };
  "backup.run": { params: BackupRunParams; result: Done };
  "backup.access": { params: BackupAccessParams; result: BackupAccessReply };
  "background.get": { params: BackgroundGetParams; result: BackgroundReply };
  "background.set": { params: BackgroundSetParams; result: BackgroundReply };
  "screen.set": { params: ScreenSetParams; result: Done };
  "page.log": { params: PageLogParams; result: Done };
  "report.get": { params: ReportGetParams; result: ReportGetReply };
  "agents.check": { params: AgentsCheckParams; result: Done };
  "setup.get": { params: SetupGetParams; result: SetupGetReply };
}

/** The first message on every connection. */
export type HelloParams = {
  api_version: number;
  /** From the fragment of the address that `/start` redirects to. */
  page_secret?: string | null;
};

export type HelloReply = {
  api_version: number;
  /** The helper's own version. */
  version: string;
  /**
   * New each time the helper starts. A client that held rows from another run drops them all and loads again,
   * because the database may be an older one that was put back.
   */
  run_id: string;
  /** The change number now. Every later write reaches this client as a `changed` message. */
  change: number;
  /** The methods that this helper answers. A client hides what needs any other one. */
  methods: Array<string>;
};

/** Asks for a page of the chats, the latest activity first. Those that are archived are in it too. */
export type ChatsListParams = {
  /** The `next` of the page before. Leave it out for the first page. */
  after?: string | null;
  /** From 1 to 200. 50 when left out. */
  limit?: number | null;
};

export type ChatsListReply = {
  /** The change number of the snapshot the page was read from. */
  change: number;
  /**
   * The chats in order. After them come every project, on the first page only, and each chat's newest segment, its newest turn with that turn's segment,
   * its newest summary, and its approvals and questions that wait for an answer.
   */
  rows: Array<Row>;
  /** Where the next page starts. Null on the last page. */
  next: string | null;
};

/** Asks for a page of one chat's thread, newest first. */
export type ChatHistoryParams = {
  chat_id: string;
  /** The `before` of the page before: only rows at a lower position. Leave it out for the newest page. */
  before?: number | null;
  /** From 1 to 200. 50 when left out. */
  limit?: number | null;
};

export type ChatHistoryReply = {
  /** The change number of the snapshot the page was read from. */
  change: number;
  /**
   * Messages, tool calls, approvals and questions, by position with the newest first. After them come the turns
   * they belong to, with their segments, subagents and usage. A turn that spans two pages comes with both.
   */
  rows: Array<Row>;
  /** Where the next page starts. Null once the start of the chat is reached. */
  before: number | null;
};

/** Asks for every change that a chat's tool calls made to a file. */
export type ChatChangesParams = { chat_id: string };

/** One part of a chat, whole. */
export type ChatRowsReply = {
  /** The change number of the snapshot the rows were read from. */
  change: number;
  rows: Array<Row>;
};

/** Asks for every subagent of a chat, however old. */
export type ChatSubagentsParams = { chat_id: string };

/** Asks for every artefact of a chat, with all its versions. */
export type ChatArtefactsParams = { chat_id: string };

/** Asks for a page of the artefacts of every chat, the newest first. */
export type ArtefactsListParams = {
  /** The `next` of the page before. Leave it out for the first page. */
  after?: string | null;
  /** From 1 to 200. 50 when left out. */
  limit?: number | null;
};

export type ArtefactsListReply = {
  /** The change number of the snapshot the page was read from. */
  change: number;
  /** The artefacts in order, and then every version of each. */
  rows: Array<Row>;
  /** Where the next page starts. Null on the last page. */
  next: string | null;
};

/** Asks for an address that shows one version of an HTML artefact. */
export type ArtefactOpenParams = {
  artefact_id: string;
  /** The `position` of the version. */
  position: number;
};

export type ArtefactOpenReply = {
  /**
   * It is on the helper's second port and works once, within a minute. Scripts run in it if the artefact allows them
   * now.
   */
  address: string;
};

/** Stops the scripts of an HTML artefact in every version of it, or lets them run again. */
export type ArtefactSetScriptsParams = { artefact_id: string; allowed: boolean };

/** Keeps what the user filled in on an HTML artefact, what of it went to the chat, or both. One that is left out stays as it is. */
export type ArtefactSaveAnswersParams = { artefact_id: string; answers?: { [key in string]: Answer } | null; sent_answers?: { [key in string]: Answer } | null };

/** Asks for a page of the rows written after a change number, the oldest change first. */
export type ChangesSinceParams = {
  change: number;
  /** From 1 to 200. 200 when left out. A page can hold more, because one write is never split. */
  limit?: number | null;
};

export type ChangesSinceReply = {
  /** The change number to ask from next time. The client now has everything up to it. */
  change: number;
  rows: Array<Row>;
  /** The chats that were deleted meanwhile, as `gone` told of them. */
  gone: Array<Gone>;
  /** True when there are later changes to ask for now. */
  more: boolean;
};

/**
 * Looks for messages of the user and of the agents that have every word of a text. The last word may be the start of a
 * longer one. An empty text gives the last message of each chat.
 */
export type SearchFindParams = {
  text: string;
  /** How many chats to give, from 1 to 10,000. 50 when left out. */
  limit?: number | null;
  /** Only the chats of this project. */
  project_id?: string | null;
  /** Only what was said in this agent's part of a chat. */
  agent?: Agent | null;
  /** Only the messages of the turns that started at this time or later. */
  since?: number | null;
};

export type SearchFindReply = {
  /** The chats with a match, the newest hit first. Those that are archived are in it too. */
  results: Array<SearchResult>;
  /** How many chats match, with those that the limit leaves out. */
  total: number;
};

export type SearchResult = {
  chat_id: string;
  /** How many of the chat's messages match. */
  count: number;
  /** The one that fits the text best. */
  hit: SearchHit;
};

/** A message that matches. */
export type SearchHit = {
  message_id: string;
  /** The message's place in the chat's thread. */
  position: number;
  role: Role;
  /** The agent of the segment that the message is in. */
  agent: Agent;
  /** Set when a subagent wrote the message. */
  subagent_id: string | null;
  /** When the message's turn started. */
  at: number;
  /** The words around the first matches, or the start of the message when the text is empty. Secrets are hidden. */
  snippet: Array<SnippetPiece>;
};

export type SnippetPiece = { text: string; is_match: boolean };

/** Asks for the figures of every plan, and for what one chat has used. */
export type UsageGetParams = { chat_id?: string | null };

export type UsageGetReply = {
  quota: Array<QuotaMeter>;
  /** Null when no chat was asked for. */
  chat: ChatUsage | null;
};

/** One meter of a plan. A pool with no meter, such as one of credits, has one with an empty `meter`. */
export type QuotaMeter = {
  agent: Agent;
  /** When the agent reported it. */
  seen_at: number;
  pool: string;
  meter: string;
  label: string;
  /** How long the meter runs, as an ISO 8601 duration such as `PT5H`. */
  window: string | null;
  used_percent: number | null;
  resets_at: number | null;
  /** The state of the pool, as sent, such as `available`, `exhausted` or `unavailable`. */
  state: string | null;
};

/** What a chat has used. The context figures are of its newest turn that has them. */
export type ChatUsage = {
  context_used: number | null;
  context_size: number | null;
  /** One for each agent the chat has had, in order. */
  tokens: Array<AgentTokens>;
};

/** The tokens of one agent over a whole chat. */
export type AgentTokens = {
  agent: Agent;
  /** What was read for the first time, with what was then written to the cache. */
  input: number;
  /** What came from the cache. */
  cached: number;
  output: number;
};

/** Asks for the saved layout of the panels. */
export type LayoutGetParams = Record<symbol, never>;

export type LayoutGetReply = {
  /** Null until one is saved. */
  layout: Layout | null;
};

/** Saves the layout of the panels, for every client. */
export type LayoutSetParams = { layout: PanelLayout };

/** The reply of a method that has nothing to tell. */
export type Done = Record<symbol, never>;

/** Asks which agents there are and what each one offers. */
export type AgentsListParams = Record<symbol, never>;

export type AgentsListReply = { agents: Array<AgentChoice> };

/** Why an agent can't be started. The commands are to run in a terminal. */
export type AgentProblem =
  | { kind: "not_installed"; install_command: string }
  | {
      kind: "too_old";
      /** The oldest version that works. */
      needed_version: string;
      update_command: string;
    }
  | { kind: "no_node" }
  | { kind: "no_adapter" };

/** One agent. `options` and `commands` are those of its last session, and empty before the first one. */
export type AgentChoice = {
  agent: Agent;
  /** False when the agent can't be started on this PC. `problem` then says why. */
  is_available: boolean;
  problem: AgentProblem | null;
  /**
   * The name of the plan that the agent's account is on, such as `Claude Pro`. Null until the agent has told of it,
   * and for an agent that never does.
   */
  plan: string | null;
  /** The version of the agent itself, not of its adapter. Null when it is not known. */
  version: string | null;
  /** The version that jdesk was tested with. Null unless the installed one is newer. */
  tested_version: string | null;
  /** Whether its stored sign-in worked when it was last used. Null when it has not been used yet. */
  is_signed_in: boolean | null;
  /** What signs it in, to run in a terminal. Null for an agent that is not available. */
  sign_in_command: string | null;
  options: SessionOptions;
  commands: Array<SlashCommand>;
  /** The model of its last session, to offer for a new chat. Null before the first one, like `effort`. */
  model: string | null;
  effort: string | null;
  /** The mode in which the agent asks before it acts. Null for an agent that is not available. */
  mode: string | null;
};

/** Asks what a folder would make an agent run without asking. */
export type FolderInspectParams = {
  /** A full path, or one that starts with `~`. */
  folder: string;
  agent: Agent;
};

export type FolderInspectReply = {
  /** The full path. */
  folder: string;
  /** A chat can start with nothing more to ask when there are none. */
  runs: Array<FolderRun>;
  /** Stands for exactly this list, and goes back in `folder.trust`. */
  listed: string;
};

/** One thing that a folder makes an agent run. */
export type FolderRun = {
  kind: RunKind;
  /** The command, or the address of a server that is not a program. */
  runs: string;
  /** The file that says so, as a path from the folder. */
  file: string;
};

export type RunKind = "hook" | "mcp_server";

/** Allows what a folder makes an agent run. It fails with `folder_changed` when the list is another one by now. */
export type FolderTrustParams = {
  folder: string;
  agent: Agent;
  /** The `listed` that `folder.inspect` gave. */
  listed: string;
};

/** Asks for the files in a folder, for the list that opens when `@` is typed. */
export type FolderFilesParams = { folder: string };

export type FolderFilesReply = {
  /** Paths from the folder, with `/` between their parts. A git repo leaves out the files it ignores. */
  files: Array<string>;
  /** True when the folder has too many files to list them all. */
  more: boolean;
};

/**
 * Starts the agent of a new chat while the user types its first prompt. A `chat.start` with the same folder, agent and options
 * then uses it. It is ended when none comes. Send it again as the user goes on typing, and after a new choice.
 */
export type ChatPrepareParams = { folder: string; agent: Agent; model?: string | null; effort?: string | null; mode?: string | null };

/** Makes a chat and sends its first prompt. */
export type ChatStartParams = {
  /** The working folder: a full path, or one that starts with `~`. */
  folder: string;
  agent: Agent;
  /** The agent's own choice when left out, like `effort`. */
  model?: string | null;
  effort?: string | null;
  /** The mode in which the agent asks before it acts when left out. */
  mode?: string | null;
  text: string;
  attachments?: Array<Attachment> | null;
  /** The summary of a project that goes to the agent in front of the prompt. */
  summary_id?: string | null;
  /** Makes a repeat safe: a second start with the same ID makes no chat, and gives the first one. See `chat.prompt`. */
  prompt_id?: string | null;
};

/**
 * Starts the agent of a chat that sleeps while the user types a prompt. The chat goes to sleep again when none comes. Send
 * it again as the user goes on typing.
 */
export type ChatWakeParams = { chat_id: string };

/** The chat's rows have gone out in a `changed` before this. */
export type ChatStartReply = { chat_id: string };

/** Sends a prompt. It waits in the queue while a turn runs, unless it is for that turn, and it wakes a chat that sleeps. */
export type ChatPromptParams = {
  chat_id: string;
  /** It may be empty for a prompt with an attachment. */
  text: string;
  /** Files that `POST /content` took. The helper reads their type and size from the bytes. */
  attachments?: Array<Attachment> | null;
  /** A UUID that the client makes, which becomes the prompt's ID. The same prompt sent again with it changes nothing. */
  prompt_id?: string | null;
  /** Hands the prompt to the turn that runs. It waits in the queue when the agent can't take it. The default is false. */
  into_turn?: boolean | null;
};

/** The reply to `POST /content`. */
export type ContentReply = {
  /** The SHA-256 of the bytes, which names them from now on. */
  hash: string;
};

/** Takes a waiting prompt out of the queue. With none left, the queue is no longer held. */
export type ChatRemovePromptParams = { chat_id: string; prompt_id: string };

/** Sends the prompts that are held. */
export type ChatReleaseQueueParams = { chat_id: string };

/** Cancels a turn. Naming it keeps a late cancel from hitting the turn that follows. */
export type ChatCancelParams = {
  chat_id: string;
  /** The turn to cancel. Null cancels what a turn left running in the background. */
  turn_id: string | null;
};

/** Sets a chat's model, effort level or mode. A chat that sleeps gets it at its next start. */
export type ChatSetOptionParams = {
  chat_id: string;
  option: OptionKind;
  /** The `value` of one of the choices that the chat's segment lists. */
  value: string;
};

/** Asks what a handover to another agent would send. Nothing is sent or changed. */
export type ChatPreviewHandoverParams = {
  chat_id: string;
  /** The agent that goes on with the chat. */
  agent: Agent;
  /** Its own choice when left out. */
  model?: string | null;
};

export type HandoverPreview = {
  /** The chat's newest summary and the messages said last, with `[secret hidden]` in the place of each secret. */
  text: string;
  /** How many secrets are hidden in it. */
  hidden_count: number;
  /** Stands for exactly this text and this agent, and goes back in `chat.handover`. */
  preview_id: string;
};

/**
 * Hands a chat over to another agent. The text of the preview goes out in front of the next prompt. It fails with
 * `preview_changed` when the text is another one by now.
 */
export type ChatHandoverParams = {
  chat_id: string;
  agent: Agent;
  model?: string | null;
  /** The `preview_id` that `chat.previewHandover` gave. */
  preview_id: string;
};

/** Records that the user has seen the chat up to a change number. A lower number than before changes nothing. */
export type ChatSeenParams = { chat_id: string; change: number };

/** Gives a chat a title of the user's own. Null goes back to the title that its agent gave it. */
export type ChatRenameParams = { chat_id: string; title: string | null };

/** Archives a chat, or brings it back. An archived chat takes no prompt. */
export type ChatArchiveParams = { chat_id: string; archived: boolean };

/** Deletes a chat for good, with the chats that its turns started. The agent's own session is left alone. */
export type ChatDeleteParams = { chat_id: string };

/** Answers an approval. The first answer wins, and a later one gets `already_answered`. */
export type ApprovalAnswerParams = {
  /** The ID of the approval's row. */
  id: string;
  /** The `optionId` of one of its options. */
  option_id: string;
};

/** Answers a question, in the same way. */
export type QuestionAnswerParams = {
  /** The ID of the question's row. */
  id: string;
  answer: QuestionAnswer;
};

export type QuestionAnswer = { action: "accept"; content: { [key in string]: JsonValue } } | { action: "decline" };

/**
 * Has the summary model sum up a chat, from the chat's record. The reply comes at once, and the summary is a row once it is
 * written.
 */
export type SummaryWriteParams = { chat_id: string };

/** Asks which summaries are being written. */
export type SummaryWorkParams = Record<symbol, never>;

/** Asks for the summary of a project. With the automatic summaries on, one that is old is made again in the background. */
export type ProjectSummaryParams = { project_id: string };

export type ProjectSummaryReply = {
  /** Null until there is one. */
  summary: ProjectSummary | null;
  /** How many chats of the project have turns that the summary doesn't cover. */
  uncovered_chats: number;
  /** When a new one was asked for, while it is not written yet. */
  asked_at: number | null;
  /** What went wrong the last time, since the helper started. */
  problem: string | null;
};

export type ProjectSummary = {
  /** Another one each time the summary is made. */
  id: string;
  project_id: string;
  done: string;
  /** The chats that it was made from, the latest activity first. */
  chats: Array<SummedUpChat>;
  agent: Agent;
  /** Null for the agent's own default. */
  model: string | null;
  written_at: number;
};

/** What the summary of one chat adds to that of its project, in its own words. */
export type SummedUpChat = {
  chat_id: string;
  summary_id: string;
  /** Empty when nothing was decided, like `left`. */
  decided: string;
  left: string;
};

/** Asks what `project.updateSummary` would take. Nothing is sent to a model. */
export type ProjectUpdateCostParams = { project_id: string };

export type ProjectUpdateCostReply = {
  /** The chats that are summed up first. */
  chats: number;
  /** The turns of the summary model, for those chats and for the project. */
  turns: number;
};

/**
 * Sums up each chat of the project with a turn since its last summary, and then makes the project's summary again. The
 * reply comes at once.
 */
export type ProjectUpdateSummaryParams = { project_id: string };

export type SummaryWorkReply = {
  /** The one that is written now and the ones that wait for it, in order. */
  chats: Array<ChatToSumUp>;
  /** The chats whose last summary was not written, since the helper started. */
  failed: Array<FailedSummary>;
};

export type ChatToSumUp = { chat_id: string; asked_at: number };

export type FailedSummary = { chat_id: string; reason: string };

/**
 * Asks each agent for the sessions that jdesk did not start. Their rows go out before the reply. The helper also does it
 * by itself, when a client opens the chat list and the last time was over an hour ago.
 */
export type OutsideRefreshParams = Record<symbol, never>;

export type OutsideRefreshReply = {
  /** The agents that did not answer. */
  failed: Array<Agent>;
};

/** Brings a session from outside in as a chat, or brings in what is new in it. */
export type OutsideReadParams = {
  /** The ID of the session's row. */
  id: string;
};

export type OutsideReadReply = { chat_id: string };

/** Keeps one chat from outside in step with its session until the connection closes. Each connection follows one chat. */
export type OutsideFollowParams = {
  /** Null follows no chat. */
  chat_id: string | null;
};

/** Goes on with a chat from outside in a copy of its session, which jdesk runs. */
export type OutsideForkParams = { chat_id: string };

/** Asks whether the program that has the chat's session open can be closed from here. */
export type OutsideHolderParams = { chat_id: string };

export type OutsideHolderReply = {
  /**
   * Names the program for `outside.close`. Null for one that can't be closed: it works, a terminal shows it, or nothing
   * tells.
   */
  closable: string | null;
};

/** Closes the program that has the chat's session open, when it still can be closed. The session is free after it. */
export type OutsideCloseParams = {
  chat_id: string;
  /** What `outside.holder` named. Another program is never closed. */
  holder: string;
};

/**
 * Archives a session from outside that is not a chat yet. It becomes a chat with nothing in it, and is read when that is
 * opened.
 */
export type OutsideArchiveParams = {
  /** The ID of the session's row. */
  id: string;
};

/** Asks for the MCP servers of a chat: the ones that its agent last started with, and the ones it has called. */
export type ChatServersParams = { chat_id: string };

export type ChatServersReply = {
  servers: Array<ChatServer>;
  /** How many turns the chat has, also those that called no server. */
  turns: number;
};

/** One MCP server of a chat. */
export type ChatServer = {
  name: string;
  /** Null for a server that is known only by its calls, such as one of a plugin. */
  origin: ServerOrigin | null;
  /** Null when the agent has told nothing of it. */
  state: ServerState | null;
  /** The tools that the chat has called, the most used first. */
  tools: Array<CalledTool>;
  /** The turns that called it, in order. A turn that didn't is left out. */
  turns: Array<CallingTurn>;
};

/** Where a server of a chat is from. */
export type ServerOrigin = "agent" | "jdesk";

/** What an agent tells of a server that it can't use. */
export type ServerState = "failed" | "needs_sign_in";

export type CalledTool = { name: string; calls: number };

export type CallingTurn = {
  /** The number of the turn in the chat, from 1. */
  turn: number;
  calls: number;
};

/** Asks for the user's list of MCP servers. */
export type ServersListParams = Record<symbol, never>;

export type ServersListReply = {
  /** In the order they were added. A secret has no text in it. */
  servers: Array<McpServer>;
};

/** Adds a server, or replaces the one with the same ID. A chat gets it from its next start on. */
export type ServersSaveParams = { server: McpServer };

/** Takes a server off the list. One that is not there changes nothing. */
export type ServersRemoveParams = { server_id: string };

/**
 * Asks for the MCP servers that the user has set up in the agents that are installed. It reads the agents' own files. No
 * address, command, header or variable is in the reply.
 */
export type ServersFoundParams = Record<symbol, never>;

export type ServersFoundReply = {
  /** In the order of their names. */
  servers: Array<FoundServer>;
};

/** A server that at least one agent has in the user's own config. Nothing but its name comes from there. */
export type FoundServer = {
  name: string;
  /** The agents that have it. Two servers of one name are two rows when their addresses or commands differ. */
  agents: Array<Agent>;
  /** The ID of the same server on jdesk's own list. Its switch is there. */
  listed_id: string | null;
  sharing: Sharing;
  /** Whether it has a secret that an agent would get. */
  has_token: boolean;
};

/** Whether the other agents get a server, or why they can't. */
export type Sharing = "on" | "off" | "not_needed" | "name_taken" | "needs_sign_in" | "missing_variable" | "unsupported";

/** Hands a server that an agent has to the agents that lack it, or stops that. It counts from a chat's next start on. */
export type ServersShareParams = {
  server: string;
  /** An agent that has it. Two agents can have different servers of one name. */
  agent: Agent;
  is_on: boolean;
};

/** Asks for the images that the user has given to MCP servers. */
export type ServersImagesParams = Record<symbol, never>;

export type ServersImagesReply = { images: Array<ServerImage> };

/** An image that belongs to the name of a server, whether or not a server has that name now. */
export type ServerImage = {
  server: string;
  /** The hash of its content file. */
  hash: string;
};

/** Gives the servers of this name an image that was uploaded, or takes theirs away. */
export type ServersSetImageParams = {
  server: string;
  /** The hash of the upload. Null for no image. */
  hash: string | null;
};

/** One MCP server. */
export type McpServer = {
  /** A UUID that the client makes for a new server. */
  id: string;
  /** Letters, digits, `-` and `_`. No two servers have the same one. */
  name: string;
  /** False for a server that no agent gets. */
  is_on: boolean;
  connection: ServerConnection;
};

/** How an agent reaches a server. */
export type ServerConnection = { kind: "command"; command: string; arguments: Array<string>; variables: Array<ServerValue> } | { kind: "http"; address: string; headers: Array<ServerValue> };

/** An environment variable of a command, or a header of an address. */
export type ServerValue = {
  name: string;
  /** Null in a reply when the value is secret. Null in `servers.save` keeps the value that the server has. */
  value: string | null;
  is_secret: boolean;
};

/** Asks for what the user has chosen, and for what counts now. */
export type SettingsGetParams = Record<symbol, never>;

export type SettingsGetReply = {
  settings: Settings;
  idle_minutes: Limit;
  live_limit: Limit;
  /** Null until the agents have been asked for their sessions. */
  older_chats: OlderChats | null;
  backup: BackupState;
};

/** A limit that counts now. */
export type Limit = {
  value: number;
  /** The environment variable that sets it, and that wins over the user's choice. Null when it is not set. */
  variable: string | null;
};

/** How far the reading of the chats from outside is. */
export type OlderChats = {
  /** Those that are chats now, and those that could not be read. */
  done: number;
  total: number;
};

export type BackupState = {
  folder: string;
  /** False when it is inside the data folder, where one disk failure takes both. */
  is_elsewhere: boolean;
  /** The environment variable that sets the folder, if one does. */
  variable: string | null;
  /** False when the folder is missing or its drive is gone. No backup is made then. */
  is_there: boolean;
  /** How much the backups take. */
  bytes: number;
  /** Null when the folder isn't there. */
  free_bytes: number | null;
  /** Null until the first backup. */
  last_at: number | null;
  /** Set when the last one failed. */
  failed_at: number | null;
  /** Why it failed. Null too when it was before the helper's last start. */
  problem: string | null;
  /** One is made now, or as soon as the helper gets to it. */
  is_running: boolean;
};

/** Replaces what the user has chosen. It counts at once. */
export type SettingsSetParams = { settings: Settings };

/** A field that is null has not been chosen. */
export type Settings = {
  new_chat: NewChatSettings;
  summaries: SummarySettings;
  backup: BackupSettings;
  /** How many minutes a chat does nothing before it sleeps. */
  idle_minutes: number | null;
  /** How many chats may be awake at once. */
  live_limit: number | null;
  /** Whether the messages of the chats from outside are read in the background. They are when it is null. */
  read_older_chats: boolean | null;
  /** Whether the PC stays awake while a chat works. */
  keep_awake: boolean;
  alerts: AlertSettings;
  /** Whether a chat may start subagents in other agents. Null counts as yes. */
  subagents_in_other_agents: boolean | null;
};

/** Which news of a chat becomes a Windows alert. None does until the user turns it on. */
export type AlertSettings = {
  needs_answer: boolean;
  finished: boolean;
  /** Also for a turn that has stalled. */
  failed: boolean;
};

/** What a new chat starts with. A client puts it in `chat.start`. */
export type NewChatSettings = {
  /** The model with the agent that runs it. Null for those of the last chat. */
  model: ChosenModel | null;
  /** A level of that model. Null for that of the agent's last chat. */
  effort: string | null;
  mode: SharedMode;
};

/** The summaries of chats. */
export type SummarySettings = {
  /** False when none is written, shown or sent. What was written stays. */
  is_on: boolean;
  /** The model that writes them, with the agent that runs it. The text of a chat goes to it. */
  model: ChosenModel;
  /** Whether a chat is summed up when it goes to sleep. */
  is_automatic: boolean;
};

/** The daily backup. Its folder is not among the settings, because it is checked before it is saved. */
export type BackupSettings = {
  /** False when none is made by itself. The copy before a change to the database is always made. */
  is_on: boolean;
};

/**
 * Has the backups go to another folder, once it has passed the checks. It is made when it isn't there. The old one stays
 * as it is.
 */
export type BackupSetFolderParams = {
  /** A Linux path or a Windows one, such as `D:\\jdesk`. Null for the folder inside the data folder. */
  folder: string | null;
};

export type BackupSetFolderReply = {
  /** The folder that is no longer used. Null when it is the same one. */
  old_folder: string | null;
};

/** Makes a backup now, also with the daily one off. The reply comes at once. */
export type BackupRunParams = Record<symbol, never>;

/** Asks who else can open the backup folder, when it is on a Windows drive. Windows takes a moment to tell. */
export type BackupAccessParams = Record<symbol, never>;

export type BackupAccessReply = {
  /** The other Windows accounts. Null when that can't be told. */
  others: Array<string> | null;
};

/** Asks whether jdesk keeps running with no window open, as Windows has it. Only the installed copy answers it. */
export type BackgroundGetParams = Record<symbol, never>;

export type BackgroundReply = {
  /** Whether the Windows task is there. */
  is_on: boolean;
  /** Why the task doesn't do its work. */
  problem: string | null;
};

/** Adds the Windows task or takes it away. It can take half a minute, until the task runs. */
export type BackgroundSetParams = { is_on: boolean };

export type ChosenModel = {
  agent: Agent;
  /** Null for the agent's own default. */
  model: string | null;
};

/** What an agent may do without asking, under one name for every agent. */
export type SharedMode = "ask" | "edits" | "auto" | "full" | "plan";

/** Says which chat the user is looking at, so no alert comes for it. It counts until the connection closes. */
export type ScreenSetParams = {
  /** Null when no chat is on screen, and when the window does not have the focus. */
  chat_id: string | null;
};

/** Puts what went wrong in a page in the helper's log. Lines over the limit of a minute are left out. */
export type PageLogParams = { source: PageSource; lines: Array<PageLine> };

/** The page that a line is from. */
export type PageSource = {
  /** The build of the interface, in digits and the letters a to f. */
  build: string;
  browser: Browser;
};

export type Browser = {
  name: BrowserName;
  /** The first number of its version. */
  version: number;
};

/** The window of jdesk is Edge too. */
export type BrowserName = "Chrome" | "Edge" | "Firefox" | "Safari" | "another browser";

export type PageLine = {
  /** When it happened first, in UTC milliseconds. */
  at: number;
  page: PageKind;
  event: PageEvent;
  /** How often it happened since it was last told. */
  count: number;
};

/** The address of a page, without the chat that is in it. */
export type PageKind = "/" | "/desk" | "/new" | "/chat" | "/chat/changes" | "/chat/answers" | "/outside" | "/artefacts" | "/archive" | "/search" | "/settings" | "another page";

export type PageEvent =
  | {
      kind: "error";
      from: ErrorSource;
      name: ErrorName;
      /** Null for a text that is not the browser's own. */
      words: BrowserWords | null;
      /** Where the code was, the innermost place first. */
      places: Array<CodePlace>;
    }
  | {
      kind: "not_loaded";
      what: LoadedKind;
      /** Null for a file that is not one of jdesk's own. */
      file: string | null;
    }
  | { kind: "socket_closed"; code: number }
  | { kind: "socket_back"; after_milliseconds: number }
  | { kind: "slow_request"; method: string; milliseconds: number }
  | { kind: "slow_opening"; milliseconds: number };

/** How an error came to light. The last ones are of the parts of the page that go on after a failure. */
export type ErrorSource =
  | "an error that nothing caught"
  | "a promise that nothing caught"
  | "the page could not start"
  | "a page could not be opened"
  | "a request of an agent could not be drawn"
  | "the chats could not be loaded"
  | "a chat could not be loaded"
  | "an older page of a chat could not be loaded"
  | "a part of a chat could not be loaded"
  | "the artefacts could not be loaded"
  | "the layout could not be loaded"
  | "the missed changes could not be loaded"
  | "a message of the helper is not valid"
  | "a row of the helper is not valid";

/** The types of errors that a line can name. */
export type ErrorName =
  | "TypeError"
  | "ReferenceError"
  | "RangeError"
  | "SyntaxError"
  | "URIError"
  | "EvalError"
  | "AggregateError"
  | "ChunkLoadError"
  | "AbortError"
  | "TimeoutError"
  | "NetworkError"
  | "NotAllowedError"
  | "NotFoundError"
  | "InvalidStateError"
  | "QuotaExceededError"
  | "SecurityError"
  | "ZodError"
  | "RequestError"
  | "ConnectionLostError"
  | "Error"
  | "another error";

/** What browsers say themselves, without the value or the name that follows. */
export type BrowserWords =
  | "Cannot read properties of undefined"
  | "Cannot read properties of null"
  | "Cannot set properties of undefined"
  | "Cannot set properties of null"
  | "is not a function"
  | "is not a constructor"
  | "is not defined"
  | "is not iterable"
  | "Cannot access a variable before initialization"
  | "Assignment to constant variable"
  | "Illegal invocation"
  | "Converting circular structure to JSON"
  | "Failed to fetch dynamically imported module"
  | "Failed to fetch"
  | "Maximum call stack size exceeded"
  | "Invalid array length"
  | "Invalid time value";

export type LoadedKind = "script" | "style" | "font" | "picture";

/** A place in one of jdesk's own scripts. */
export type CodePlace = { file: string; line: number; column: number };

/**
 * Asks for a text about this jdesk with its logs, for someone who looks into a problem. It names no chat and no folder. It
 * can take half a minute, because Windows is asked too.
 */
export type ReportGetParams = { source: PageSource };

export type ReportGetReply = { text: string };

/** Has an agent open a session with no prompt, to see whether its sign-in works. `agents.list` then has the answer. */
export type AgentsCheckParams = { agent: Agent };

/**
 * Asks what the user has set up in each agent. It reads the agents' own files and changes nothing. No text of them is in
 * the reply, and neither is a header or a variable of a server.
 */
export type SetupGetParams = Record<symbol, never>;

export type SetupGetReply = {
  /** The agents that are installed. */
  agents: Array<AgentSetup>;
};

/** What every chat with the agent starts with. What a chat's folder adds is not in it. */
export type AgentSetup = {
  agent: Agent;
  instructions: Instructions;
  /** The names of the user's own skills, in order. */
  skills: Array<string>;
  servers: Array<SetupServer>;
};

/** The file with the user's own instructions. */
export type Instructions = {
  /** It starts with `~`. For a file that is missing, where it would be. */
  path: string;
  state: InstructionsState;
};

export type InstructionsState = "ok" | "differs" | "missing";

export type SetupServer = {
  name: string;
  from: ServerSource;
  /** Whether jdesk hands it over with a token. It is false for a server of the agent's own, where nothing looks for one. */
  has_token: boolean;
};

export type ServerSource = "agent" | "jdesk";

/** The protocol's own version, `"2.0"` in every message. */
export type Protocol = "2.0";

/** Chosen by the client, and sent back with the reply. */
export type RequestID = number | string;

export type RequestMessage = { jsonrpc: Protocol; id: RequestID; method: string; params: JsonValue };

export type ReplyMessage = { jsonrpc: Protocol; id: RequestID; result: JsonValue };

export type ErrorMessage = {
  jsonrpc: Protocol;
  /** Null when the request was too broken to read its ID. */
  id: RequestID | null;
  error: ErrorBody;
};

export type ErrorBody = {
  /** The JSON-RPC number. */
  code: number;
  message: string;
  data: ErrorData;
};

export type ErrorData = { code: ErrorCode };

/** The reason for an error, for code to act on. */
export type ErrorCode =
  | "bad_request"
  | "unknown_method"
  | "bad_params"
  | "hello_first"
  | "wrong_version"
  | "not_signed_in"
  | "unknown_chat"
  | "unknown_request"
  | "agent_unavailable"
  | "agent_not_ready"
  | "agent_failed"
  | "option_refused"
  | "folder_missing"
  | "folder_not_trusted"
  | "folder_changed"
  | "content_missing"
  | "unknown_artefact"
  | "live_limit"
  | "low_memory"
  | "not_running"
  | "already_answered"
  | "not_queued"
  | "preview_changed"
  | "open_elsewhere"
  | "not_closed"
  | "turn_running"
  | "session_gone"
  | "summaries_off"
  | "backup_folder_refused"
  | "background_failed"
  | "nothing_said"
  | "read_only"
  | "internal";

/** A message the helper sends without being asked. */
export type HelperMessage = { jsonrpc: Protocol } & (
  | { method: "changed"; params: Changed }
  | { method: "stream"; params: Stream }
  | { method: "gone"; params: Gone }
  | { method: "behind" }
  | { method: "agents_changed" }
  | { method: "quota_changed" }
  | { method: "settings_changed" }
  | { method: "summary_work_changed" }
  | { method: "heartbeat" }
);

export type HelperEvent =
  | { method: "changed"; params: Changed }
  | { method: "stream"; params: Stream }
  | { method: "gone"; params: Gone }
  | { method: "behind" }
  | { method: "agents_changed" }
  | { method: "quota_changed" }
  | { method: "settings_changed" }
  | { method: "summary_work_changed" }
  | { method: "heartbeat" };

/** The rows of one write, each as it is after the write. */
export type Changed = { change: number; rows: Array<Row> };

/**
 * New text at the end of a message that is still being written. The message's row comes first, in a `changed`,
 * and its text is saved about four times a second. A client adds the text when `offset` is the length of the text
 * it holds, and otherwise waits for the next `changed`.
 */
export type Stream = {
  /** The message's ID. */
  id: string;
  /** Where the text starts, in UTF-16 units, as JavaScript counts the length of a string. */
  offset: number;
  text: string;
};

/**
 * A chat was rebuilt or deleted. The client drops the rows it holds of the chat, except the chat's own row,
 * and then asks for `chat.history` again. It does the same when `changes.since`
 * brings a chat's row with a new `generation`, once it has the last page.
 */
export type Gone = { chat_id: string; generation: number; change: number };

/** One row of any table, with the table's name beside it. */
export type Row =
  | { table: "chat"; row: Chat }
  | { table: "project"; row: Project }
  | { table: "segment"; row: Segment }
  | { table: "turn"; row: Turn }
  | { table: "message"; row: Message }
  | { table: "tool_call"; row: ToolCall }
  | { table: "subagent"; row: Subagent }
  | { table: "approval"; row: Approval }
  | { table: "question"; row: Question }
  | { table: "summary"; row: Summary }
  | { table: "outside_session"; row: OutsideSession }
  | { table: "usage"; row: Usage }
  | { table: "layout"; row: Layout }
  | { table: "artefact"; row: Artefact }
  | { table: "artefact_version"; row: ArtefactVersion };

/**
 * `agent`, `source`, `is_shared`, `queue`, `turn_started_at` and `child` are read from other tables with the row. The store sends the chat again
 * when they change. The store sets `activity_change`.
 */
export type Chat = {
  id: string;
  /** Null for a chat in a folder outside any repo. */
  project_id: string | null;
  /** The working folder. */
  folder: string;
  /** The agent's title for the chat. */
  title: string | null;
  /** The title the user typed, or that the chat which started this one gave it. It wins over `title`. */
  title_by_user: string | null;
  origin: Origin;
  /** Set for a chat that another chat started. */
  parent_chat_id: string | null;
  parent_turn_id: string | null;
  /** How it goes with what the other chat asked. Null for a chat that no other one started. */
  child: ChildOrigin | null;
  /** False once any part of the chat's trace is gone. */
  trace_whole: boolean;
  mode: string | null;
  model: string | null;
  effort: string | null;
  archived_at: number | null;
  /** The change number the user has seen this chat up to. */
  seen_change: number;
  /** Why the last start failed. */
  last_error: string | null;
  /** A chat waits for an answer while a chat that it started does. */
  state: ChatStatus;
  /** True while the waiting prompts stay in the queue until the user sends them. */
  queue_held: boolean;
  queue_held_reason: HoldReason | null;
  /** One line on what the chat does now, or did last. */
  activity: string | null;
  /** The agent of the newest segment. Null for a chat with no segment. */
  agent: Agent | null;
  /** Every agent that the chat used, each once, the newest first. */
  agents: Array<Agent>;
  /** The source of the newest segment, or `live` for a chat with none. */
  source: SegmentSource;
  /** Whether the chat is in the session that another program started it in, so that both can add to it. */
  is_shared: boolean;
  /** The prompts that wait to be sent, in order. */
  queue: Array<WaitingPrompt>;
  /** When the running turn started. Null with none running. */
  turn_started_at: number | null;
  /**
   * Goes up when the chat is rebuilt or deleted. A client then drops what it holds of the chat and asks
   * for its history again.
   */
  generation: number;
  created_at: number;
  last_activity_at: number;
  /**
   * The change number of the write that last set `last_activity_at`. The chat list has the highest first. A time is
   * no guide to the order, because the clock can jump back. A chat that another program runs has the number of the chat
   * before it in time, and those with the same number are in the order of `last_activity_at`.
   */
  activity_change: number;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** What another chat asked of a chat that it started, and how that goes. It is about the chat's first turn only. */
export type ChildOrigin = {
  parent_chat_id: string;
  /** The turn that started the chat. */
  parent_turn_id: string;
  prompt: string;
  /** `running` also while the chat waits for a place and while its agent starts. */
  status: TurnStatus;
  started_at: number;
  ended_at: number | null;
};

/** A git repo, which its chats are grouped under. */
export type Project = {
  id: string;
  name: string;
  /**
   * The address of the repo's remote, such as `example.com/team/lists`, whether it is reached by SSH or HTTPS.
   * Null for a repo with no remote, which is known by its path.
   */
  remote: string | null;
  /** Where the repo was when it was first found. */
  path: string | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** A prompt in a chat's queue. Its ID becomes the ID of the turn that it starts, if it starts one. */
export type WaitingPrompt = {
  id: string;
  text: string;
  attachments: Array<Attachment>;
  /** The agent has it, and takes it into the turn that runs at its next step. */
  goes_in: boolean;
};

/** What the chat does now. `approval` and `question` are a turn that waits for the user. */
export type ChatStatus = "idle" | "starting" | "working" | "stopping" | "approval" | "question";

/** Why the waiting prompts are held. */
export type HoldReason = "turn_failed" | "cancelled" | "start_failed" | "agent_stopped" | "open_elsewhere" | "no_place";

export type Origin = "jdesk" | "prepared" | "outside";

/** One stretch of a chat in one agent session. */
export type Segment = {
  id: string;
  chat_id: string;
  /** The segment's place among its chat's segments. */
  position: number;
  agent: Agent;
  /** The agent's own ID for the session. */
  session_id: string | null;
  adapter_version: string | null;
  engine_version: string | null;
  /** What the session lets the user choose. Null until it is open. */
  options: SessionOptions | null;
  /** The slash commands the session offers. Null until the agent has sent them. */
  commands: Array<SlashCommand> | null;
  /** The number the next line from the agent gets. Row IDs are built from it. */
  next_line: number;
  /** True until the handover text has gone out. */
  handover_pending: boolean;
  source: SegmentSource;
  /** The session that the segment's own starts as a copy of. */
  fork_of: string | null;
  read_cursor: string | null;
  /** True when a read did not reach the chat's first message. */
  read_short: boolean;
  /** True while it has only what the user and the agent said. The rest comes when the chat is opened. */
  messages_only: boolean;
  hidden: boolean;
  started_at: number;
  ended_at: number | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

export type OptionKind = "model" | "effort" | "mode";

export type SessionOptions = {
  models: Array<OptionChoice>;
  efforts: Array<OptionChoice>;
  /** Effort levels advertised for each model, when the agent supplies profiles. */
  model_efforts?: { [key in string]: Array<string> };
  /** The permission modes. */
  modes: Array<OptionChoice>;
};

export type OptionChoice = { value: string; name: string };

/** Where a command comes from, as far as the agent tells. */
export type CommandSource = "user" | "project" | "plugin" | "account" | "skill" | "agent";

/** A command that is typed with a `/` in front. */
export type SlashCommand = {
  name: string;
  description: string;
  source: CommandSource;
  /** Null for a command that takes no text after its name. */
  input: CommandInput | null;
};

export type CommandInput = { hint: string };

export type Agent = "claude" | "codex" | "antigravity";

/** How a segment's rows arrived: from a session jdesk ran, or from one it read or loaded. */
export type SegmentSource = "live" | "read" | "load";

export type Turn = {
  id: string;
  segment_id: string;
  /** The turn's place among its segment's turns. */
  position: number;
  kind: TurnKind;
  status: TurnStatus;
  /** The turn has had no news for a while. It is still running. */
  stalled: boolean;
  /** The PC slept while the turn was running. */
  slept: boolean;
  /** As the agent gave it. */
  stop_reason: string | null;
  error: string | null;
  cancel_step: CancelStep | null;
  /** The agent's plan entries. */
  plan: JsonValue | null;
  started_at: number;
  ended_at: number | null;
  /** The start of what the user asked, 300 characters at most. Null for a turn with no prompt. */
  prompt_start: string | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/**
 * `late` is a turn the agent started with no prompt open. `answer` is one whose prompt is the answer to a question.
 * `summary` is one that writes a summary of the chat.
 */
export type TurnKind = "prompt" | "late" | "answer" | "summary";

export type TurnStatus = "running" | "ended" | "cancelled" | "cut_short" | "failed";

/** The step of a cancel that ended the turn. */
export type CancelStep = "cancel_sent" | "input_closed";

export type Message = {
  id: string;
  turn_id: string;
  chat_id: string;
  /** The message's place in the chat's thread, which it shares with tool calls, approvals and questions. */
  position: number;
  role: Role;
  /** Set when a subagent wrote the message. */
  subagent_id: string | null;
  /** Groups the pieces of one reply. */
  agent_message_id: string | null;
  /** The whole text, or its start when `text_bytes` is set. */
  text: string;
  /** The length of the whole text in bytes of UTF-8. Set when the text is too long for the row. */
  text_bytes: number | null;
  /** Set when the text is in a content file. A long message has none while it is still being written. */
  content_hash: string | null;
  /** The images and files that go with the message. */
  attachments: Array<Attachment>;
  /** False while the message is still being written. */
  final: boolean;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** A content file with the name it has for the user. */
export type Attachment = {
  /** The SHA-256 of the bytes, as 64 lowercase hexadecimal digits. */
  hash: string;
  name: string;
  mime_type: string;
  size: number;
};

/** `handover` is the text jdesk sends to start a segment. */
export type Role = "user" | "agent" | "thought" | "handover";

export type ToolCall = {
  id: string;
  turn_id: string;
  chat_id: string;
  /** The call's place in the chat's thread. */
  position: number;
  /** The agent's own ID for the call. */
  agent_tool_id: string;
  /** Set when a subagent made the call. */
  subagent_id: string | null;
  subagent_title: string | null;
  /** As the agent gave it, like `status`. A value jdesk does not know is kept. */
  kind: string;
  title: string;
  status: string;
  /** The paths the call touched. */
  locations: Array<string>;
  has_text: boolean;
  /** They count as changes only when `status` is `completed`. */
  diffs: Array<FileDiff>;
  /** The content hashes of the images in the output. */
  attachments: Array<string>;
  long_running: boolean;
  started_at: number;
  ended_at: number | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** One change that a tool call made to a file. An agent may send the change of one file in several parts. */
export type FileDiff = {
  path: string;
  /** How many lines the change adds. */
  added: number;
  removed: number;
  /** The content file with the change as a unified diff. It has the changed parts and no file names. */
  diff_hash: string;
};

export type Subagent = {
  id: string;
  chat_id: string;
  turn_id: string;
  agent_session_id: string | null;
  /** The ID of the tool call that started the subagent. */
  agent_tool_id: string | null;
  /** The subagent that started this one. `None` when the chat's own agent did. */
  parent_subagent_id: string | null;
  title: string | null;
  kind: string | null;
  /** The model that runs it, by the agent's own name. */
  model: string | null;
  effort: string | null;
  /** As the agent gave it, such as `running` or `idle`. */
  state: string;
  stop_reason: string | null;
  /**
   * Where the subagent started in the chat's thread: at the call that started it, or else at the first thing it
   * said or did.
   */
  position: number | null;
  /** The start of what the subagent was asked, 300 characters at most. Null when its agent does not send it. */
  prompt_start: string | null;
  /** The start of its answer, in the same way. Null until it is done. */
  answer_start: string | null;
  started_at: number;
  ended_at: number | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/**
 * Permission the agent asks for. `kind`, `title`, `command` and `locations` are those of the tool call it is for,
 * as they were when the agent asked.
 */
export type Approval = {
  id: string;
  turn_id: string;
  chat_id: string;
  /** The approval's place in the chat's thread. */
  position: number;
  /** The tool call that asked. */
  tool_call_id: string | null;
  /** The JSON-RPC ID the answer goes back to. */
  request_id: JsonValue;
  /** Set when a subagent asked. */
  subagent_id: string | null;
  subagent_title: string | null;
  /** As the agent gave it. */
  kind: string;
  title: string;
  /** The whole command, for a call that runs one and says which. */
  command: string | null;
  locations: Array<string>;
  /** The choices, as ACP gives them: `{ "optionId", "name", "kind" }`. */
  options: JsonValue;
  asked_at: number;
  answered_at: number | null;
  /** The ID of the chosen option. `"cancelled"` when the turn ended first. */
  answer: JsonValue | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** A question the agent asks, as a form. */
export type Question = {
  id: string;
  turn_id: string;
  chat_id: string;
  /** The question's place in the chat's thread. */
  position: number;
  /** The tool call that asked. */
  tool_call_id: string | null;
  /**
   * The JSON-RPC ID the answer goes back to. Null for a question whose answer goes to the agent as a prompt. Such a
   * question can stay open after its turn.
   */
  request_id: JsonValue | null;
  /** Set when a subagent asked. */
  subagent_id: string | null;
  subagent_title: string | null;
  message: string;
  /** The form's JSON schema. Its properties keep the agent's order. */
  options: JsonValue;
  asked_at: number;
  answered_at: number | null;
  /** `{ "action": "accept", "content": { ... } }` or `{ "action": "decline" }`. `"cancelled"` when the turn ended first. */
  answer: JsonValue | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** A summary of a chat, written by a model that read the chat. */
export type Summary = {
  id: string;
  chat_id: string;
  /** The project of the chat. Null for a chat in a folder outside any repo. */
  project_id: string | null;
  agent: Agent;
  /** Null for one that the chat's own agent wrote in a turn, and for the agent's own default. */
  model: string | null;
  /** In how many parts the chat was read. More than one for a chat that was too long for the model. */
  parts: number;
  /** The whole reply, with secrets hidden. */
  raw: string;
  written_at: number;
  change: number;
};

/** A session that an agent lists and that jdesk did not start. */
export type OutsideSession = {
  id: string;
  agent: Agent;
  /** The agent's own ID for the session. */
  session_id: string;
  project_id: string | null;
  /** The session's working folder. */
  folder: string;
  title: string | null;
  /** When the session last changed, as the agent says. */
  updated_at: number;
  /**
   * The same time just after jdesk loaded the session, because a load can move it. Null for an agent whose sessions are
   * read.
   */
  updated_after_load: number | null;
  /** The chat that the session became. */
  chat_id: string | null;
  /** True once its chat is deleted, or the agent no longer lists the session. */
  hidden: boolean;
  change: number;
};

export type Usage = {
  id: string;
  turn_id: string;
  subagent_id: string | null;
  context_used: number | null;
  context_size: number | null;
  /** Token counts by model, with those of the whole turn under `total`. */
  tokens: JsonValue | null;
  /** What the session has cost up to this turn, in the currency that `extra` names. */
  cost: number | null;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** A file in a chat's artefacts folder. Each content it has had is an `ArtefactVersion`. */
export type Artefact = {
  id: string;
  chat_id: string;
  /** The path from the chat's artefacts folder. */
  path: string;
  kind: ArtefactKind;
  /** Whether the scripts of an HTML artefact run, in every version of it. They do until the user turns them off. */
  scripts_allowed: boolean;
  /** What the user last filled in on an HTML artefact, in any version of it. */
  answers: { [key in string]: Answer } | null;
  /** The answers that last went to the chat in a message. */
  sent_answers: { [key in string]: Answer } | null;
  created_at: number;
  change: number;
  extra: { [key in string]: JsonValue };
};

export type Answer = boolean | number | string | Array<string>;

export type ArtefactKind = "markdown" | "image" | "text" | "html" | "other";

export type ArtefactVersion = {
  id: string;
  artefact_id: string;
  /** The turn that ran when the file changed. Null when none did. */
  turn_id: string | null;
  /** The version's place among those of its artefact, from 1. */
  position: number;
  content_hash: string;
  size: number;
  /** When the file changed. */
  seen_at: number;
  change: number;
  extra: { [key in string]: JsonValue };
};

/** Where the interface's panels are. There is one row, with the ID `layout`. */
export type Layout = { id: string; layout: PanelLayout; change: number };

/** The names are the interface's own, and the helper does not check them. */
export type PanelLayout = {
  docks: Docks;
  folded: Array<string>;
  hidden: Array<string>;
  /** The projects that the user gave a place in the chat list, in order. */
  projects: Array<string>;
  /** How wide an open artefact is, in CSS pixels. Null for the width it starts with. */
  artefact_width: number | null;
};

export type Docks = { left: Dock; right: Dock; bottom: Dock };

export type Dock = {
  is_open: boolean;
  /** In the order they are shown. */
  panels: Array<string>;
  /** In CSS pixels. Null for a dock that has the size it starts with. */
  width: number | null;
};

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;
