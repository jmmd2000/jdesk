import { z } from "zod";
import { agent, sessionOptions, slashCommand, uncheckedRow } from "./rows";

// The helper's replies to requests. Every read carries the change number of the snapshot it was made from.

export const helloReply = z.object({ version: z.string(), change: z.number().int() });

/** A page of `chat` and `project` rows, with the approvals and questions of those chats that wait for an answer. `next` is the cursor of the next page, and null on the last one. */
export const chatsListReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  next: z.string().nullable(),
});

/** A page of one chat's rows, with their turns and segments. `before` is the position to ask for next, and null once the first row is in. */
export const chatHistoryReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  before: z.number().int().nullable(),
});

/** `change` is the number the page reaches, and `gone` lists the chats that were deleted or rebuilt on the way. */
export const changesSinceReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  gone: z.array(z.string()),
  more: z.boolean(),
});

/** The reply to a request that only does something. */
export const doneReply = z.object({});

export const startReply = z.object({ chat_id: z.string() });

/**
 * `options` and `commands` are what the agent offered in its last session, with empty lists before the first one. `model`, `effort` and `mode`
 * are the ones a new chat gets.
 */
const agentChoice = z.object({
  agent,
  is_available: z.boolean(),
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

/** The reply to `POST /content`, which is not a message on the socket. */
export const contentReply = z.object({ hash: z.string() });
