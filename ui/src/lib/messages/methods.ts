import type { z } from "zod";
import type { Methods } from "$lib/generated/api";
import {
  backupAccessReply,
  backupSetFolderReply,
  agentsListReply,
  artefactOpenReply,
  artefactsListReply,
  changesSinceReply,
  chatHistoryReply,
  chatPartReply,
  chatPreviewHandoverReply,
  chatServersReply,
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
  serversListReply,
  settingsGetReply,
  setupGetReply,
  projectSummaryReply,
  projectUpdateCostReply,
  summaryWorkReply,
  usageGetReply,
} from "./replies";

/**
 * The parameters of the methods that the helper doesn't have yet. The parts of the interface that use them stay hidden until the helper
 * names them in its reply to `hello`.
 */
export interface PlannedParams {
  "setup.get": Record<never, never>;
}

export type MethodName = keyof Methods | keyof PlannedParams;

export type ParamsOf<Name extends MethodName> = Name extends keyof Methods ? Methods[Name]["params"] : Name extends keyof PlannedParams ? PlannedParams[Name] : never;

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
  "summary.write": doneReply,
  "summary.work": summaryWorkReply,
  "project.summary": projectSummaryReply,
  "project.updateCost": projectUpdateCostReply,
  "project.updateSummary": doneReply,
  "chat.servers": chatServersReply,
  "servers.list": serversListReply,
  "servers.save": doneReply,
  "servers.remove": doneReply,
  "settings.get": settingsGetReply,
  "settings.set": doneReply,
  "backup.setFolder": backupSetFolderReply,
  "backup.run": doneReply,
  "backup.access": backupAccessReply,
  "agents.check": doneReply,
  "outside.refresh": outsideRefreshReply,
  "outside.read": outsideReadReply,
  "outside.follow": doneReply,
  "outside.fork": doneReply,
  "search.find": searchFindReply,
  "setup.get": setupGetReply,
} satisfies Record<MethodName, z.ZodType>;

export type ReplyOf<Name extends MethodName> = z.output<(typeof replySchemas)[Name]>;
