import type { z } from "zod";
import type { Methods } from "$lib/generated/api";
import {
  agentsListReply,
  artefactOpenReply,
  artefactsListReply,
  changesSinceReply,
  chatHistoryReply,
  chatPartReply,
  chatPreviewHandoverReply,
  chatStartReply,
  chatsListReply,
  doneReply,
  folderFilesReply,
  folderInspectReply,
  helloReply,
  layoutGetReply,
  outsideReadReply,
  outsideRefreshReply,
  searchFindReply,
  setupGetReply,
  usageGetReply,
} from "./replies";
import type { Agent } from "./rows";

/**
 * The parameters of the methods that the helper doesn't have yet. The parts of the interface that use them stay hidden until the helper
 * names them in its reply to `hello`.
 */
export interface PlannedParams {
  "chat.subagents": { chat_id: string };
  "chat.previewHandover": { chat_id: string; agent: Agent; model: string | null };
  "chat.handover": { chat_id: string; agent: Agent; model: string | null; preview_id: string };
  "chat.archive": { chat_id: string; archived: boolean };
  "chat.delete": { chat_id: string };
  "note.write": { chat_id: string };
  "outside.refresh": Record<never, never>;
  "outside.read": { id: string };
  "outside.follow": { chat_id: string | null };
  "outside.fork": { chat_id: string };
  "search.find": { text: string; limit: number };
  "setup.get": Record<never, never>;
}

/** Parameters that a method of the helper doesn't take yet. */
interface PlannedExtras {
  /** The note to send with the first message. */
  "chat.start": { note_id?: string };
}

export type MethodName = keyof Methods | keyof PlannedParams;

type BuiltParams<Name extends keyof Methods> = Name extends keyof PlannedExtras ? Methods[Name]["params"] & PlannedExtras[Name] : Methods[Name]["params"];

export type ParamsOf<Name extends MethodName> = Name extends keyof Methods ? BuiltParams<Name> : Name extends keyof PlannedParams ? PlannedParams[Name] : never;

/** The schema of each method's reply. */
export const replySchemas = {
  hello: helloReply,
  "chats.list": chatsListReply,
  "chat.history": chatHistoryReply,
  "chat.changes": chatPartReply,
  "chat.artefacts": chatPartReply,
  "chat.subagents": chatPartReply,
  "artefacts.list": artefactsListReply,
  "artefact.open": artefactOpenReply,
  "artefact.setScripts": doneReply,
  "changes.since": changesSinceReply,
  "usage.get": usageGetReply,
  "layout.get": layoutGetReply,
  "layout.set": doneReply,
  "agents.list": agentsListReply,
  "folder.inspect": folderInspectReply,
  "folder.trust": doneReply,
  "folder.files": folderFilesReply,
  "chat.start": chatStartReply,
  "chat.prompt": doneReply,
  "chat.removePrompt": doneReply,
  "chat.releaseQueue": doneReply,
  "chat.cancel": doneReply,
  "chat.setOption": doneReply,
  "chat.seen": doneReply,
  "chat.previewHandover": chatPreviewHandoverReply,
  "chat.handover": doneReply,
  "chat.archive": doneReply,
  "chat.delete": doneReply,
  "approval.answer": doneReply,
  "question.answer": doneReply,
  "note.write": doneReply,
  "outside.refresh": outsideRefreshReply,
  "outside.read": outsideReadReply,
  "outside.follow": doneReply,
  "outside.fork": doneReply,
  "search.find": searchFindReply,
  "setup.get": setupGetReply,
} satisfies Record<MethodName, z.ZodType>;

export type ReplyOf<Name extends MethodName> = z.output<(typeof replySchemas)[Name]>;
