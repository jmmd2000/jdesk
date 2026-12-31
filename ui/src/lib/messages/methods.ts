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

export type MethodName = keyof Methods;

export type ParamsOf<Name extends MethodName> = Methods[Name]["params"];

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
  "chat.rename": doneReply,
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
