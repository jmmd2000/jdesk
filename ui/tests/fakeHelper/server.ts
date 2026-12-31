import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import path from "node:path";
import { WebSocketServer, type WebSocket } from "ws";
import { fillRecord, liveReply, liveReplyID, saveLiveReply } from "./chats.ts";
import { FakeRecord } from "./record.ts";

// A stand-in for the helper: the API over a WebSocket, and the built interface with a strict content policy.
// It is for tests and for looking at the interface. It checks no sign-in and is not part of the build.

const heartbeatInterval = 5_000;
const wordInterval = 120;
/** The whole row of a growing reply is sent once for this many words. */
const wordsPerSave = 3;

const buildFolder = path.join(import.meta.dirname, "../../build");
const contentTypes: Record<string, string> = {
  ".css": "text/css",
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};

interface Request {
  id: number;
  method: string;
  params: { change?: number; chat_id?: string; before?: number | null; limit?: number };
}

/** SvelteKit puts an element with this style attribute in every page. It reads out the new page's title to a screen reader. */
const announcerStyleHash = "sha256-S8qMpvofolR8Mpjy4kQvEm7m1q8clzU4dfDH0AmvZjo=";

/** The policy allows the start script by its hash, and nothing else that is written into the page. */
function contentPolicy(page: string): string {
  const scripts = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(match => `'sha256-${createHash("sha256").update(match[1]).digest("base64")}'`);
  return [
    "default-src 'none'",
    `script-src 'self' ${scripts.join(" ")}`,
    `style-src-attr 'unsafe-hashes' '${announcerStyleHash}'`,
    ...["style-src 'self'", "img-src 'self'", "font-src 'self'", "connect-src 'self'"],
    ...["base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'"],
  ].join("; ");
}

async function serveFile(request: IncomingMessage, response: ServerResponse): Promise<void> {
  const { pathname } = new URL(request.url ?? "/", "http://127.0.0.1");
  const file = path.join(buildFolder, pathname);
  const type = contentTypes[path.extname(file)];
  try {
    if (type && file.startsWith(buildFolder)) {
      response.writeHead(200, { "content-type": type }).end(await readFile(file));
      return;
    }
    const page = await readFile(path.join(buildFolder, "index.html"), "utf8");
    response.writeHead(200, { "content-type": contentTypes[".html"], "content-security-policy": contentPolicy(page) }).end(page);
  } catch {
    response.writeHead(404).end();
  }
}

function answer(record: FakeRecord, { method, params }: Request): object {
  const limit = params.limit ?? 100;
  switch (method) {
    case "hello":
      return { version: "0.0.0", change: record.change };
    case "chats.list":
      return { change: record.change, rows: record.listChats(), next: null };
    case "chat.history":
      if (!record.hasChat(params.chat_id ?? "")) throw new Error("No such chat");
      return { change: record.change, ...record.historyPage(params.chat_id ?? "", params.before ?? null, limit) };
    case "changes.since":
      return { ...record.changedSince(params.change ?? 0, limit), gone: [] };
    default:
      throw new Error(`Unknown method ${method}`);
  }
}

/** Adds a word to the live reply at a time. The turn stays running when the text is all there. */
function growReply(record: FakeRecord, broadcast: (method: string, params: object) => void): void {
  const words = liveReply.split(/(?<=\s)/);
  let text = "";
  let count = 0;
  const timer = setInterval(() => {
    const word = words[count];
    broadcast("stream", { id: liveReplyID, offset: text.length, text: word });
    text += word;
    count += 1;
    const isLast = count === words.length;
    if (isLast || count % wordsPerSave === 0) broadcast("changed", { rows: [saveLiveReply(record, text, isLast)] });
    if (isLast) clearInterval(timer);
  }, wordInterval);
}

export function startFakeHelper(port: number): Server {
  const record = new FakeRecord();
  fillRecord(record, Date.now());
  saveLiveReply(record, "", false);

  const server = createServer((request, response) => void serveFile(request, response));
  const sockets = new WebSocketServer({ server, path: "/api" });
  const send = (socket: WebSocket, message: object) => socket.send(JSON.stringify({ jsonrpc: "2.0", ...message }));
  const broadcast = (method: string, params: object) => sockets.clients.forEach(socket => send(socket, { method, params }));

  sockets.on("connection", socket => {
    socket.on("message", data => {
      const request: Request = JSON.parse(String(data));
      try {
        send(socket, { id: request.id, result: answer(record, request) });
      } catch (error) {
        send(socket, { id: request.id, error: { code: -32000, message: String(error) } });
      }
    });
  });
  sockets.once("connection", () => growReply(record, broadcast));
  setInterval(() => broadcast("heartbeat", {}), heartbeatInterval);
  return server.listen(port, "127.0.0.1");
}
