import { createHash } from "node:crypto";
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import path from "node:path";
import { WebSocketServer, type WebSocket } from "ws";
import { API_VERSION, type ErrorCode } from "../../src/lib/generated/api.ts";
import { ApiError, errorBody } from "./apiError.ts";
import { fillArtefacts } from "./artefacts.ts";
import { ArtefactServer } from "./artefactServer.ts";
import { chatIDs, fillRecord, liveReply } from "./chats.ts";
import { serveContent, storeContent } from "./content.ts";
import { fakeMethods } from "./methods.ts";
import { fillSummaries } from "./summaries.ts";
import { FakeRecord } from "./record.ts";
import { FakeSignIns } from "./signIns.ts";
import { FakeTurns } from "./turns.ts";

// A stand-in for the helper: the API over a WebSocket, and the built interface with a strict content policy.
// It is for tests and for looking at the interface. Its start address never runs out, and it is not part of the build.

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
  params: { api_version?: number; page_secret?: string | null; text?: string; prompt_id?: string };
}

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

/** Whether a request came from another web server. `Host` has to be the helper's own, and so does the `Origin` of a write and of the WebSocket. */
function isForeign({ method, headers }: IncomingMessage, port: number): boolean {
  const host = `127.0.0.1:${port}`;
  const needsOrigin = method === "POST" || headers.upgrade !== undefined;
  const isOwnOrigin = headers.origin === `http://${host}` || (headers.origin === undefined && !needsOrigin);
  return headers.host !== host || !isOwnOrigin;
}

/** What a browser that is not signed in can't have. */
function isRefused({ method, headers }: IncomingMessage, pathname: string, signIns: FakeSignIns): boolean {
  if (pathname === "/content" && method === "POST") return !signIns.hasSecret(headers.cookie, headers["x-page-secret"]);
  return (pathname === "/api" || pathname.startsWith("/content")) && !signIns.hasCookie(headers.cookie);
}

function signIn(address: string, response: ServerResponse, signIns: FakeSignIns): void {
  const headers = signIns.start(address);
  if (headers) response.writeHead(303, headers).end();
  else response.writeHead(403).end();
}

async function serve(request: IncomingMessage, response: ServerResponse, artefactOrigin: string, signIns: FakeSignIns): Promise<void> {
  const { pathname } = new URL(request.url ?? "/", "http://127.0.0.1");
  if (pathname === "/start") return signIn(request.url ?? "", response, signIns);
  if (isRefused(request, pathname, signIns)) return void response.writeHead(401).end();
  if (pathname === "/api") return void response.writeHead(426).end();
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

function findRefusal(method: string, params: Request["params"], hasSecret: boolean): ErrorCode | null {
  if (method !== "hello") return "hello_first";
  if (params.api_version !== API_VERSION) return "wrong_version";
  return hasSecret ? null : "not_signed_in";
}

export interface FakeHelperPorts {
  /** The interface and the API. */
  interface: number;
  /** HTML artefacts. */
  artefacts: number;
  /** Where the hostile page tries to send things. The fake helper doesn't listen on it. */
  outside: number;
}

/** Resolves once both of its ports answer. */
export async function startFakeHelper({ interface: port, artefacts: artefactPort, outside }: FakeHelperPorts, previewPages = 0): Promise<void> {
  const interfaceOrigin = `http://127.0.0.1:${port}`;
  const record = new FakeRecord();
  fillRecord(record, Date.now());
  fillSummaries(record, Date.now());
  fillArtefacts(record, Date.now(), { interfaceOrigin, outsideOrigin: `http://127.0.0.1:${outside}` }, previewPages);
  const artefactServer = new ArtefactServer(artefactPort, [interfaceOrigin, ...developmentOrigins]);

  const signIns = new FakeSignIns(port);
  /** The connections that said hello. The others are sent nothing. */
  const greeted = new Set<WebSocket>();
  const server = createServer((request, response) => {
    if (isForeign(request, port)) response.writeHead(403).end();
    else void serve(request, response, artefactServer.origin, signIns);
  });
  const sockets = new WebSocketServer({ server, path: "/api", verifyClient: ({ req }: { req: IncomingMessage }) => !isForeign(req, port) && signIns.hasCookie(req.headers.cookie) });
  const send = (socket: WebSocket, message: object) => socket.send(JSON.stringify({ jsonrpc: "2.0", ...message }));
  let isLosing = false;
  const broadcast = (method: string, params?: object) => {
    if (!isLosing) greeted.forEach(socket => send(socket, { method, params }));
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
  const methods = fakeMethods(record, turns, artefactServer, {
    chatGone: chatID => {
      const deleted = record.deleteChat(chatID);
      broadcast("gone", deleted);
      broadcast("changed", { change: deleted.change, rows: [] });
    },
    settingsChanged: () => broadcast("settings_changed"),
    summaryWorkChanged: () => broadcast("summary_work_changed"),
  });

  async function answer({ id, method, params }: Request): Promise<object> {
    if (method === "chat.prompt" && params.text?.startsWith("Miss")) loseMessages();
    try {
      const run = methods.get(method);
      if (!run) throw new ApiError("unknown_method");
      return { id, result: await run(params) };
    } catch (error) {
      return { id, error: errorBody(error) };
    }
  }

  /** The first message has to be a hello that the helper accepts. Any other one ends the connection. */
  function greet(socket: WebSocket, { id, method, params }: Request, cookies: string | undefined): void {
    const refusal = findRefusal(method, params, signIns.hasSecret(cookies, params.page_secret));
    if (refusal) {
      send(socket, { id, error: errorBody(new ApiError(refusal)) });
      socket.close();
      return;
    }
    greeted.add(socket);
    void answer({ id, method, params }).then(message => send(socket, message));
  }

  const droppedIDs = new Set<string>();
  /** The connection drops before the first reply to a message that starts with "Drop". */
  function isDropped({ params: { text, prompt_id: promptID = "" } }: Request): boolean {
    if (!text?.startsWith("Drop") || droppedIDs.has(promptID)) return false;
    droppedIDs.add(promptID);
    return true;
  }

  sockets.on("connection", (socket, { headers }) => {
    socket.on("message", data => {
      const request: Request = JSON.parse(String(data));
      if (!greeted.has(socket)) greet(socket, request, headers.cookie);
      else void answer(request).then(message => (isDropped(request) ? socket.terminate() : send(socket, message)));
    });
    socket.on("close", () => greeted.delete(socket));
  });
  // The turn stays running when the text is all there.
  sockets.once("connection", () => turns.type(chatIDs.liveTurn, liveReply, () => undefined));
  setInterval(() => broadcast("heartbeat"), heartbeatInterval);
  const servers = [server.listen(port, "127.0.0.1"), artefactServer.listen()];
  await Promise.all(servers.map(started => once(started, "listening")));
}
