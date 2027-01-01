import { randomUUID } from "node:crypto";
import { API_VERSION, type Methods } from "../../src/lib/generated/api.ts";
import type { MethodName, ParamsOf } from "../../src/lib/messages/methods.ts";
import type { Agent, Attachment, QuestionAnswer } from "../../src/lib/messages/rows.ts";
import { agentChoices, commands, firstChoices, homeFolder, inspectFolder, sessionOptions } from "./agents.ts";
import { ApiError } from "./apiError.ts";
import type { ArtefactServer } from "./artefactServer.ts";
import { hasContent, readBytes } from "./content.ts";
import { listFiles } from "./files.ts";
import { handOver, holdText, previewHandover } from "./handover.ts";
import { FakeOutside } from "./outside.ts";
import type { FakeRecord } from "./record.ts";
import { reportText } from "./report.ts";
import { findText } from "./search.ts";
import { findServers, listServerImages, listServers, readChatServers, removeServer, saveServer, setServerImage, shareServer } from "./servers.ts";
import { backUp, backupAccess, readBackground, readSettings, saveSettings, setBackupFolder, turnBackground } from "./settings.ts";
import { agentSetups } from "./setup.ts";
import type { FakeTurns } from "./turns.ts";
import { FakeSummaries } from "./summaries.ts";
import { readUsage } from "./usage.ts";

type ResultOf<Name extends MethodName> = Methods[Name]["result"];
type Handlers<Name extends MethodName> = { [Method in Name]: (params: ParamsOf<Method>) => ResultOf<Method> | Promise<ResultOf<Method>> };

/** The methods of the parts beside a chat's turns. */
type PartMethod =
  | "setup.get"
  | "outside.refresh"
  | "outside.read"
  | "outside.follow"
  | "outside.fork"
  | "outside.holder"
  | "outside.close"
  | "outside.archive"
  | "chat.prompt"
  | "chat.rename"
  | "chat.archive"
  | "chat.delete"
  | "summary.write"
  | "summary.work"
  | "project.summary"
  | "project.updateCost"
  | "project.updateSummary"
  | "search.find"
  | "chat.subagents"
  | "chat.previewHandover"
  | "chat.handover"
  | "chat.servers"
  | "servers.list"
  | "servers.save"
  | "servers.remove"
  | "servers.found"
  | "servers.share"
  | "servers.images"
  | "servers.setImage"
  | "settings.get"
  | "settings.set"
  | "backup.setFolder"
  | "backup.run"
  | "backup.access"
  | "background.get"
  | "background.set"
  | "screen.set"
  | "page.log"
  | "report.get"
  | "agents.check";

const done = {};
const runID = randomUUID();
const usualPage = 50;
const largestPage = 200;

/** The folders someone said yes to, with the list they saw. */
const trusted = new Map<string, string>();

function fullPath(folder: string): string {
  return folder.replace(/^~(?=\/|$)/, homeFolder).replace(/(?<=.)\/$/, "");
}

function checkTrust(folder: string, agent: Agent): void {
  const { runs, listed } = inspectFolder(folder, agent);
  if (runs.length > 0 && trusted.get(`${agent} ${folder}`) !== listed) throw new ApiError("folder_not_trusted");
}

/** Every made-up folder is in the home folder. */
function checkFolder(folder: string): string {
  const path = fullPath(folder);
  if (!path.startsWith(homeFolder)) throw new ApiError("folder_missing");
  return path;
}

function checkAttachments(attachments: Attachment[] | null | undefined): Attachment[] {
  const files = attachments ?? [];
  if (!files.every(attachment => hasContent(attachment.hash))) throw new ApiError("content_missing");
  return files;
}

function checkLimit(limit: number | null | undefined, usual = usualPage): number {
  const size = limit ?? usual;
  if (size < 1 || size > largestPage) throw new ApiError("bad_params");
  return size;
}

function checkIdle(record: FakeRecord, chatID: string): void {
  if (record.findChat(chatID).state !== "idle") throw new ApiError("turn_running");
}

function startChat(record: FakeRecord, turns: FakeTurns, params: ParamsOf<"chat.start">): string {
  const { agent, text, prompt_id: promptID } = params;
  const startedID = turns.findSubmitted(promptID);
  if (startedID !== undefined) return startedID;
  const first = firstChoices(agent);
  const path = checkFolder(params.folder);
  checkTrust(path, agent);
  const attachments = checkAttachments(params.attachments);
  const id = turns.newID("chat");
  const project = record.list("project").find(row => row.path === path);
  record.save({
    table: "segment",
    row: {
      id: `${id}-segment`,
      chat_id: id,
      position: 0,
      agent,
      source: "live",
      fork_of: null,
      read_short: false,
      messages_only: false,
      hidden: false,
      options: sessionOptions(agent),
      commands: commands[agent],
      started_at: Date.now(),
    },
  });
  record.save({
    table: "chat",
    row: {
      ...{ id, project_id: project?.id ?? null, folder: path, title: null, title_by_user: null, origin: "jdesk", archived_at: null, last_error: null },
      ...{
        last_activity_at: Date.now(),
        seen_change: 0,
        state: "idle",
        agent,
        agents: [agent],
        source: "live",
        is_shared: false,
        queue: [],
        queue_held: false,
        queue_held_reason: null,
        activity: null,
        turn_started_at: null,
        child: null,
        generation: 0,
      },
      ...{ model: params.model ?? first.model, effort: params.effort ?? first.effort, mode: params.mode ?? first.mode },
    },
  });
  if (params.summary_id) holdText(id, "## Done\nThe lists are sorted by date.");
  turns.submit(id, { promptID, text, attachments });
  return id;
}

/** What each method of the helper does. */
function builtMethods(record: FakeRecord, turns: FakeTurns, artefactServer: ArtefactServer): Omit<Handlers<keyof Methods>, "hello" | PartMethod> {
  /** Reads the number before the rows, as one snapshot. */
  const rowsAt = (rows: ReturnType<FakeRecord["listChats"]>) => ({ change: record.change, rows });
  return {
    "chats.list": ({ limit }) => {
      checkLimit(limit);
      return { ...rowsAt(record.listChats()), next: null };
    },
    "chat.history": ({ chat_id: chatID, before, limit }) => {
      const page = record.historyPage(record.findChat(chatID).id, before ?? null, checkLimit(limit));
      return { ...rowsAt(page.rows), before: page.before };
    },
    "chat.changes": ({ chat_id: chatID }) => rowsAt(record.chatChanges(record.findChat(chatID).id)),
    "chat.artefacts": ({ chat_id: chatID }) => rowsAt(record.listArtefacts(record.findChat(chatID).id)),
    "artefacts.list": ({ limit }) => {
      checkLimit(limit);
      return { ...rowsAt(record.listArtefacts()), next: null };
    },
    "artefact.open": ({ artefact_id: artefactID, position }) => {
      const bytes = readBytes(record.findArtefactVersion(artefactID, position).content_hash);
      if (!bytes) throw new ApiError("content_missing");
      return { address: artefactServer.offer(bytes, record.findArtefact(artefactID).scripts_allowed) };
    },
    "artefact.setScripts": ({ artefact_id: artefactID, allowed }) => {
      record.save({ table: "artefact", row: { ...record.findArtefact(artefactID), scripts_allowed: allowed } });
      return done;
    },
    "artefact.saveAnswers": ({ artefact_id: artefactID, answers, sent_answers: sentAnswers }) => {
      const artefact = record.findArtefact(artefactID);
      record.save({ table: "artefact", row: { ...artefact, answers: answers ?? artefact.answers, sent_answers: sentAnswers ?? artefact.sent_answers } });
      return done;
    },
    "changes.since": ({ change, limit }) => {
      const page = record.changedSince(change, checkLimit(limit, largestPage));
      return page;
    },
    "usage.get": ({ chat_id: chatID }) => readUsage(chatID ?? null, Date.now()),
    "layout.get": () => ({ layout: record.list("layout")[0] ?? null }),
    "layout.set": ({ layout }) => {
      record.save({ table: "layout", row: { id: "layout", layout } });
      return done;
    },
    "agents.list": () => ({ agents: agentChoices }),
    "folder.inspect": ({ folder, agent }) => inspectFolder(checkFolder(folder), agent),
    "folder.trust": ({ folder, agent, listed }) => {
      const path = checkFolder(folder);
      if (inspectFolder(path, agent).listed !== listed) throw new ApiError("folder_changed");
      trusted.set(`${agent} ${path}`, listed);
      return done;
    },
    "folder.files": ({ folder }) => ({ files: listFiles(checkFolder(folder)), more: false }),
    "chat.prepare": () => done,
    "chat.wake": () => done,
    "chat.start": params => ({ chat_id: startChat(record, turns, params) }),
    "chat.removePrompt": ({ chat_id: chatID, prompt_id: promptID }) => {
      turns.removePrompt(chatID, promptID);
      return done;
    },
    "chat.releaseQueue": ({ chat_id: chatID }) => {
      turns.releaseQueue(chatID);
      return done;
    },
    "chat.cancel": ({ chat_id: chatID, turn_id: turnID }) => {
      turns.cancel(chatID, turnID);
      return done;
    },
    "chat.setOption": ({ chat_id: chatID, option, value }) => {
      record.updateChat(chatID, { [option]: value });
      return done;
    },
    "chat.seen": ({ chat_id: chatID, change }) => {
      if (change > record.findChat(chatID).seen_change) record.updateChat(chatID, { seen_change: change });
      return done;
    },
    "approval.answer": ({ id, option_id: optionID }) => {
      turns.answerApproval(id, optionID);
      return done;
    },
    "question.answer": ({ id, answer }) => {
      turns.answerQuestion(id, answer as QuestionAnswer);
      return done;
    },
  };
}

/** What the pages have to be told of beside the rows. */
export interface News {
  chatGone: (chatID: string) => void;
  settingsChanged: () => void;
  summaryWorkChanged: () => void;
}

/** What the methods of the other parts do. */
function partMethods(record: FakeRecord, turns: FakeTurns, news: News): Handlers<PartMethod> {
  const outside = new FakeOutside(record, checkTrust);
  const summaries = new FakeSummaries(record, news.summaryWorkChanged);
  return {
    "chat.subagents": ({ chat_id: chatID }) => ({ change: record.change, rows: record.listSubagents(record.findChat(chatID).id) }),
    "chat.previewHandover": ({ chat_id: chatID }) => previewHandover(record, chatID),
    "chat.handover": ({ chat_id: chatID, agent, model, preview_id: previewID }) => {
      handOver(record, chatID, { agent, model, previewID });
      return done;
    },
    "chat.rename": ({ chat_id: chatID, title }) => {
      record.updateChat(chatID, { title_by_user: title?.trim() || null });
      return done;
    },
    "chat.archive": ({ chat_id: chatID, archived }) => {
      checkIdle(record, chatID);
      record.updateChat(chatID, { archived_at: archived ? Date.now() : null });
      return done;
    },
    "chat.delete": ({ chat_id: chatID }) => {
      checkIdle(record, chatID);
      const children = record.list("chat").filter(chat => chat.child?.parent_chat_id === chatID);
      for (const id of [chatID, ...children.map(child => child.id)]) {
        news.chatGone(id);
        record.hideSession(id);
      }
      return done;
    },
    "summary.write": ({ chat_id: chatID }) => {
      summaries.write(chatID);
      return done;
    },
    "summary.work": () => summaries.work,
    "project.summary": ({ project_id: projectID }) => summaries.ofProject(projectID),
    "project.updateCost": ({ project_id: projectID }) => summaries.costOf(projectID),
    "project.updateSummary": ({ project_id: projectID }) => {
      summaries.updateProject(projectID);
      return done;
    },
    "chat.prompt": ({ chat_id: chatID, prompt_id: promptID, text, attachments, into_turn: intoTurn }) => {
      outside.goOn(chatID, text);
      turns.submit(chatID, { promptID, text, attachments: checkAttachments(attachments), intoTurn });
      return done;
    },
    "outside.refresh": () => outside.refresh(),
    "outside.read": ({ id }) => outside.read(id),
    "outside.follow": ({ chat_id: chatID }) => {
      outside.follow(chatID);
      return done;
    },
    "outside.archive": ({ id }) => {
      outside.archive(id);
      return done;
    },
    "outside.holder": ({ chat_id: chatID }) => ({ closable: outside.findHolder(chatID) }),
    "outside.close": async ({ chat_id: chatID }) => {
      await outside.closeHolder(chatID);
      return done;
    },
    "outside.fork": async ({ chat_id: chatID }) => {
      await outside.fork(chatID);
      return done;
    },
    "search.find": params => findText(record, params, checkLimit(params.limit)),
    "chat.servers": ({ chat_id: chatID }) => readChatServers(chatID),
    "servers.list": () => ({ servers: listServers() }),
    "servers.save": ({ server }) => {
      saveServer(server);
      news.settingsChanged();
      return done;
    },
    "servers.remove": ({ server_id: serverID }) => {
      removeServer(serverID);
      news.settingsChanged();
      return done;
    },
    "servers.found": () => ({ servers: findServers() }),
    "servers.share": ({ server, agent, is_on: isOn }) => {
      shareServer(server, agent, isOn);
      news.settingsChanged();
      return done;
    },
    "servers.images": () => ({ images: listServerImages() }),
    "servers.setImage": ({ server, hash }) => {
      setServerImage(server, hash);
      news.settingsChanged();
      return done;
    },
    "settings.get": () => readSettings(),
    "backup.setFolder": ({ folder }) => {
      const oldFolder = setBackupFolder(folder);
      news.settingsChanged();
      return { old_folder: oldFolder };
    },
    "backup.run": () => {
      backUp(news.settingsChanged);
      return done;
    },
    "backup.access": () => ({ others: backupAccess() }),
    "background.get": readBackground,
    "background.set": async ({ is_on: isOn }) => await turnBackground(isOn),
    "settings.set": ({ settings }) => {
      saveSettings(settings);
      news.settingsChanged();
      return done;
    },
    "screen.set": () => done,
    "page.log": () => done,
    "report.get": () => ({ text: reportText }),
    "agents.check": ({ agent }) => {
      const choice = agentChoices.find(candidate => candidate.agent === agent);
      if (choice) choice.is_signed_in = true;
      return done;
    },
    "setup.get": () => ({ agents: agentSetups }),
  };
}

export type AnyHandler = (params: unknown) => object | Promise<object>;

/** Every method by its name. The caller checks the version and the sign-in of a `hello`. */
export function fakeMethods(record: FakeRecord, turns: FakeTurns, artefactServer: ArtefactServer, news: News): Map<string, AnyHandler> {
  const methods = { ...builtMethods(record, turns, artefactServer), ...partMethods(record, turns, news) };
  const names = ["hello", ...Object.keys(methods)];
  const hello = (): Methods["hello"]["result"] => ({ api_version: API_VERSION, version: "1.2.3", run_id: runID, change: record.change, methods: names });
  return new Map(Object.entries({ hello, ...methods }) as [string, AnyHandler][]);
}
