import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import path from "node:path";
import { WebSocketServer, type WebSocket } from "ws";
import type { Agent, Attachment, QuestionAnswer, SavedLayout } from "../../src/lib/messages/rows.ts";
import { agentChoices, commands, firstChoices, homeFolder, inspectFolder, sessionOptions } from "./agents.ts";
import { ApiError } from "./apiError.ts";
import { fillArtefacts } from "./artefacts.ts";
import { ArtefactServer } from "./artefactServer.ts";
import { chatIDs, fillRecord, liveReply } from "./chats.ts";
import { hasContent, readBytes, serveContent, storeContent } from "./content.ts";
import { listFiles } from "./files.ts";
import { handOver, holdText, previewHandover } from "./handover.ts";
import { fillNotes } from "./notes.ts";
import { FakeOutside } from "./outside.ts";
import { FakeRecord } from "./record.ts";
import { findText } from "./search.ts";
import { agentSetups } from "./setup.ts";
import { FakeTurns } from "./turns.ts";
import { readUsage } from "./usage.ts";

// A stand-in for the helper: the API over a WebSocket, and the built interface with a strict content policy.
// It is for tests and for looking at the interface. It checks no sign-in and is not part of the build.

const heartbeatInterval = 5_000;
/** Long enough for a turn to ask for something. */
const gapLength = 2_000;

/** Where `pnpm dev` serves the interface. */
const developmentOrigins = ["http://localhost:48601", "http://127.0.0.1:48601"];

const buildFolder = path.join(import.meta.dirname, "../../build");
const contentTypes: Record<string, string> = {
  ".css": "text/css",
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".webmanifest": "application/manifest+json",
  ".woff2": "font/woff2",
};

interface Request {
  id: number;
  method: string;
  params: { change?: number; before?: number | null; limit?: number } & Partial<TextParams> & { agent?: Agent; answer?: QuestionAnswer; attachments?: Attachment[] } & {
      model?: string | null;
      effort?: string | null;
      mode?: string | null;
      option?: "model" | "effort" | "mode";
      layout?: SavedLayout;
      position?: number;
      allowed?: boolean;
      archived?: boolean;
      note_id?: string | null;
    };
}

type TextParams = Record<"id" | "artefact_id" | "preview_id" | "chat_id" | "prompt_id" | "option_id" | "folder" | "listed" | "text" | "value", string>;

/** SvelteKit puts an element with this style attribute in every page. It reads out the new page's title to a screen reader. */
const announcerStyleHash = "sha256-S8qMpvofolR8Mpjy4kQvEm7m1q8clzU4dfDH0AmvZjo=";

/** The policy allows the start script by its hash, and nothing else that is written into the page. Frames come from the artefacts port only. */
function contentPolicy(page: string, artefactOrigin: string): string {
  const scripts = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(match => `'sha256-${createHash("sha256").update(match[1]).digest("base64")}'`);
  return [
    "default-src 'none'",
    `script-src 'self' ${scripts.join(" ")}`,
    `style-src-attr 'unsafe-hashes' '${announcerStyleHash}'`,
    ...["style-src 'self'", "img-src 'self'", "font-src 'self'", "connect-src 'self'", "manifest-src 'self'"],
    `frame-src ${artefactOrigin}`,
    ...["base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'"],
  ].join("; ");
}

async function serve(request: IncomingMessage, response: ServerResponse, artefactOrigin: string): Promise<void> {
  const { pathname } = new URL(request.url ?? "/", "http://127.0.0.1");
  if (pathname === "/content" && request.method === "POST") return storeContent(request, response);
  if (pathname.startsWith("/content/")) return serveContent(pathname.slice("/content/".length), response);
  return serveFile(pathname, response, artefactOrigin);
}

async function serveFile(pathname: string, response: ServerResponse, artefactOrigin: string): Promise<void> {
  const file = path.join(buildFolder, pathname);
  const type = contentTypes[path.extname(file)];
  try {
    if (type && file.startsWith(buildFolder)) {
      response.writeHead(200, { "content-type": type }).end(await readFile(file));
      return;
    }
    const page = await readFile(path.join(buildFolder, "index.html"), "utf8");
    response.writeHead(200, { "content-type": contentTypes[".html"], "content-security-policy": contentPolicy(page, artefactOrigin) }).end(page);
  } catch {
    response.writeHead(404).end();
  }
}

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

function checkAttachments(attachments: Attachment[]): Attachment[] {
  if (!attachments.every(attachment => hasContent(attachment.hash))) throw new ApiError("content_missing");
  return attachments;
}

function startChat(record: FakeRecord, turns: FakeTurns, { folder = "", agent = "claude", text = "", attachments = [], ...params }: Request["params"]): object {
  const first = firstChoices(agent);
  const path = checkFolder(folder);
  checkTrust(path, agent);
  checkAttachments(attachments);
  const id = turns.newID("chat");
  const project = record.list("project").find(row => row.path === path);
  record.save({
    table: "segment",
    row: { id: `${id}-segment`, chat_id: id, position: 0, agent, source: "live", read_short: false, hidden: false, options: sessionOptions(agent), commands: commands[agent], started_at: Date.now() },
  });
  record.save({
    table: "chat",
    row: {
      ...{ id, project_id: project?.id ?? null, folder: path, title: text.slice(0, 60), title_by_user: null, origin: "jdesk", archived_at: null, last_error: null },
      ...{ last_activity_at: Date.now(), seen_change: 0, state: "idle", agent, source: "live", queue: [], queue_held: false, activity: null, turn_started_at: null, child: null },
      ...{ model: params.model ?? first.model, effort: params.effort ?? first.effort, mode: params.mode ?? first.mode },
    },
  });
  const note = record.list("note").find(row => row.id === params.note_id);
  if (note) holdText(id, note.raw);
  turns.submit(id, text, attachments);
  return { chat_id: id };
}

type Read = (record: FakeRecord, params: Request["params"]) => object;

/** The requests that only read. */
const reads: Record<string, Read> = {
  hello: record => ({ version: "0.0.0", change: record.change }),
  "chats.list": record => ({ change: record.change, rows: record.listChats(), next: null }),
  "chat.history": (record, { chat_id = "", before = null, limit = 100 }) => ({ change: record.change, ...record.historyPage(record.findChat(chat_id).id, before, limit) }),
  "chat.changes": (record, { chat_id = "" }) => ({ change: record.change, rows: record.chatChanges(record.findChat(chat_id).id) }),
  "chat.artefacts": (record, { chat_id = "" }) => ({ change: record.change, rows: record.listArtefacts(record.findChat(chat_id).id) }),
  "chat.subagents": (record, { chat_id = "" }) => ({ change: record.change, rows: record.chatSubagents(record.findChat(chat_id).id) }),
  "chat.previewHandover": (record, { chat_id = "" }) => previewHandover(record, chat_id),
  "artefacts.list": record => ({ change: record.change, rows: record.listArtefacts(), next: null }),
  "changes.since": (record, { change = 0, limit = 100 }) => record.changedSince(change, limit),
  "search.find": (record, { text = "", limit = 30 }) => findText(record, text, limit),
  "usage.get": (_, { chat_id }) => readUsage(chat_id ?? null, Date.now()),
  "layout.get": record => ({ layout: record.list("layout")[0] ?? null }),
  "setup.get": () => ({ agents: agentSetups }),
  "agents.list": () => ({ agents: agentChoices }),
  "folder.inspect": (_, { folder = "", agent = "claude" }) => inspectFolder(checkFolder(folder), agent),
  "folder.files": (_, { folder = "" }) => ({ files: listFiles(checkFolder(folder)), more: false }),
};

type Action = (turns: FakeTurns, params: Request["params"], record: FakeRecord) => void;

/** The requests that only do something. */
const actions: Record<string, Action> = {
  "chat.prompt": (turns, { chat_id = "", text = "", attachments = [] }) => turns.submit(chat_id, text, checkAttachments(attachments)),
  "chat.removePrompt": (turns, { chat_id = "", prompt_id = "" }) => turns.removePrompt(chat_id, prompt_id),
  "chat.releaseQueue": (turns, { chat_id = "" }) => turns.releaseQueue(chat_id),
  "chat.archive": (_, { chat_id = "", archived }, record) => {
    checkIdle(record, chat_id);
    record.updateChat(chat_id, { archived_at: archived ? Date.now() : null });
  },
  "chat.cancel": (turns, { chat_id = "" }) => turns.cancel(chat_id),
  "chat.setOption": (_, { chat_id = "", option = "mode", value }, record) => record.updateChat(chat_id, { [option]: value }),
  "chat.handover": (_, { chat_id = "", agent = "claude", model, preview_id = "" }, record) => handOver(record, chat_id, { agent, model, previewID: preview_id }),
  "note.write": (turns, { chat_id = "" }) => turns.writeNote(chat_id),
  "layout.set": (_, { layout }, record) => {
    if (layout) record.save({ table: "layout", row: { id: "layout", layout } });
  },
  "artefact.setScripts": (_, { artefact_id = "", allowed = false }, record) => record.save({ table: "artefact", row: { ...record.findArtefact(artefact_id), scripts_allowed: allowed } }),
  "chat.seen": (_, { chat_id = "", change }, record) => record.updateChat(chat_id, { seen_change: change }),
  "approval.answer": (turns, { id = "", option_id = "" }) => turns.answerApproval(id, option_id),
  "question.answer": (turns, { id = "", answer = { action: "decline" } }) => turns.answerQuestion(id, answer),
  "folder.trust": (_, { agent, folder, listed = "" }) => trusted.set(`${agent} ${folder}`, listed),
};

function act(record: FakeRecord, turns: FakeTurns, { method, params }: Request): object {
  if (method === "chat.start") return startChat(record, turns, params);
  const action = actions[method];
  if (!action) throw new Error(`Unknown method ${method}`);
  action(turns, params, record);
  return {};
}

function checkIdle(record: FakeRecord, chatID: string): void {
  if (record.findChat(chatID).state !== "idle") throw new ApiError("turn_running");
}

function openArtefact(record: FakeRecord, artefactServer: ArtefactServer, { artefact_id = "", position = 1 }: Request["params"]): object {
  const bytes = readBytes(record.findArtefactVersion(artefact_id, position).content_hash);
  if (!bytes) throw new ApiError("content_missing");
  return { address: artefactServer.offer(bytes, record.findArtefact(artefact_id).scripts_allowed) };
}

/** HTML artefacts are served from the port after the one given. */
export function startFakeHelper(port: number): Server {
  const interfaceOrigin = `http://127.0.0.1:${port}`;
  const record = new FakeRecord();
  fillRecord(record, Date.now());
  fillNotes(record, Date.now());
  fillArtefacts(record, Date.now(), interfaceOrigin);
  const artefactServer = new ArtefactServer(port + 1, [interfaceOrigin, ...developmentOrigins]);
  artefactServer.listen();

  const server = createServer((request, response) => void serve(request, response, artefactServer.origin));
  const sockets = new WebSocketServer({ server, path: "/api" });
  const send = (socket: WebSocket, message: object) => socket.send(JSON.stringify({ jsonrpc: "2.0", ...message }));
  let isLosing = false;
  const broadcast = (method: string, params?: object) => {
    if (!isLosing) sockets.clients.forEach(socket => send(socket, { method, params }));
  };
  /** The real helper leaves messages out for a page that reads too slowly. */
  const loseMessages = () => {
    isLosing = true;
    setTimeout(() => {
      isLosing = false;
      broadcast("behind");
    }, gapLength);
  };
  record.onSave = row => broadcast("changed", { change: row.row.change, rows: [row] });
  const turns = new FakeTurns(record, message => broadcast("stream", message));

  const outside = new FakeOutside(record, checkTrust);
  const special: Record<string, (params: Request["params"]) => object | Promise<object>> = {
    "artefact.open": params => openArtefact(record, artefactServer, params),
    "chat.delete": ({ chat_id = "" }) => {
      checkIdle(record, chat_id);
      const childIDs = record.list("chat").filter(chat => chat.child?.parent_chat_id === chat_id);
      for (const id of [chat_id, ...childIDs.map(child => child.id)]) {
        record.deleteChat(id);
        broadcast("gone", { chat_id: id });
      }
      return {};
    },
    "outside.refresh": () => outside.refresh(),
    "outside.read": ({ id = "" }) => outside.read(id),
    "outside.follow": ({ chat_id }) => outside.follow(chat_id ?? null),
    "outside.fork": ({ chat_id = "" }) => outside.fork(chat_id),
  };

  async function answer({ id, method, params }: Request): Promise<object> {
    if (method === "chat.prompt" && params.text?.startsWith("Miss")) loseMessages();
    try {
      const result = await (special[method]?.(params) ?? reads[method]?.(record, params) ?? act(record, turns, { id, method, params }));
      return { id, result };
    } catch (error) {
      const code = error instanceof ApiError ? { data: { code: error.code } } : {};
      return { id, error: { code: -32000, message: String(error), ...code } };
    }
  }

  sockets.on("connection", socket => {
    socket.on("message", data => {
      void answer(JSON.parse(String(data))).then(message => send(socket, message));
    });
  });
  // The turn stays running when the text is all there.
  sockets.once("connection", () => turns.type(chatIDs.liveTurn, liveReply, () => undefined));
  setInterval(() => broadcast("heartbeat", {}), heartbeatInterval);
  return server.listen(port, "127.0.0.1");
}
