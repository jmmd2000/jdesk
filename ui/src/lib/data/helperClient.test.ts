import { afterEach, beforeEach, describe, expect, test, vi, type Mock } from "vitest";
import type { Report } from "./rpcSocket";
import { API_VERSION, type PageEvent } from "$lib/generated/api";
import { chatRow } from "$lib/messages/testRows";
import { HelperClient } from "./helperClient";
import { RowStore } from "./rowStore";

interface Request {
  id: number;
  method: string;
  params: Record<string, unknown>;
}

/** The interface's end of a connection. The test plays the helper. */
class TestSocket extends EventTarget {
  readonly requests: Request[] = [];
  private isClosed = false;

  send(text: string): void {
    this.requests.push(JSON.parse(text));
  }

  close(): void {
    if (this.isClosed) return;
    this.isClosed = true;
    this.dispatchEvent(new Event("close"));
  }

  open(): void {
    this.dispatchEvent(new Event("open"));
  }

  async say(message: object): Promise<void> {
    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ jsonrpc: "2.0", ...message }) }));
    await vi.advanceTimersByTimeAsync(0);
  }

  /** Answers the newest request, which has to be the one named. */
  async answer(method: string, result: object): Promise<void> {
    const request = this.requests.at(-1);
    if (request?.method !== method) throw new Error(`Expected ${method}, got ${request?.method}`);
    await this.say({ id: request.id, result });
  }
}

const chat = chatRow({ change: 5 });
const message = { id: "message-1", change: 5, turn_id: "turn-1", chat_id: "chat-1", position: 1, role: "agent", subagent_id: null, attachments: [], text: "Twice a week", final: true };

const pageSecret = "a".repeat(64);

let sockets: TestSocket[];
let store: RowStore;
let client: HelperClient;
let isSignedOut: Mock<() => Promise<boolean>>;
let report: Mock<Report>;
let note: Mock<(event: PageEvent) => void>;

function latestSocket(): TestSocket {
  const socket = sockets.at(-1);
  if (!socket) throw new Error("No socket was opened");
  return socket;
}

async function connect(change = 10, runID = "run-1"): Promise<TestSocket> {
  const socket = latestSocket();
  socket.open();
  await socket.answer("hello", { version: "1.2.3", run_id: runID, change, methods: ["chat.archive"] });
  return socket;
}

async function connectWithChat(): Promise<TestSocket> {
  const socket = await connect();
  await socket.answer("chats.list", { change: 10, rows: [{ table: "chat", row: chat }], next: null });
  client.openChat("chat-1");
  await socket.answer("chat.history", { change: 10, rows: [{ table: "message", row: message }], before: null });
  return socket;
}

beforeEach(() => {
  vi.useFakeTimers();
  sockets = [];
  store = new RowStore();
  report = vi.fn();
  note = vi.fn();
  isSignedOut = vi.fn(() => Promise.resolve(false));
  client = new HelperClient({
    store,
    report,
    note,
    isSignedOut,
    readSecret: () => pageSecret,
    createSocket: () => {
      const socket = new TestSocket();
      sockets.push(socket);
      return socket as unknown as WebSocket;
    },
  });
  client.start();
});

afterEach(() => {
  client.stop();
  vi.useRealTimers();
});

describe("a lost connection", () => {
  test("15 seconds with no heartbeat ends the socket and opens a new one", async () => {
    const socket = await connectWithChat();
    await vi.advanceTimersByTimeAsync(14_000);
    await socket.say({ method: "heartbeat", params: {} });
    await vi.advanceTimersByTimeAsync(14_000);
    expect(client.status).toBe("ready");
    expect(sockets).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(client.status).toBe("unreachable");
    expect(sockets).toHaveLength(2);
  });

  test("a connection that is made again at once has another number, while the status stays the same", async () => {
    const socket = await connectWithChat();
    expect(client.readyConnection).toBe(1);
    const statuses = new Set<string>();
    client.subscribe(() => statuses.add(client.status));
    socket.close();
    const next = await connect();
    await next.answer("changes.since", { change: 10, rows: [], gone: [], more: false });
    expect(client.readyConnection).toBe(2);
    expect([...statuses]).toEqual(["ready"]);
  });

  test("a new connection reads every change since the last one that arrived", async () => {
    const socket = await connectWithChat();
    await socket.say({ method: "changed", params: { change: 12, rows: [{ table: "message", row: { ...message, change: 12, text: "Once a week" } }] } });
    socket.close();
    const next = await connect(300);
    expect(next.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 12 } });
    await next.answer("changes.since", { change: 200, rows: [{ table: "message", row: { ...message, change: 200, text: "Every day" } }], gone: [], more: true });
    expect(next.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 200 } });
    await next.answer("changes.since", { change: 300, rows: [], gone: [], more: false });
    expect(client.status).toBe("ready");
    expect(store.chatRows("chat-1").messages[0].text).toBe("Every day");
  });

  test("a change that arrives during a catch-up doesn't hide the older ones when the connection is lost again", async () => {
    const socket = await connectWithChat();
    socket.close();
    const second = await connect(300);
    await second.say({ method: "changed", params: { change: 301, rows: [{ table: "message", row: { ...message, change: 301 } }] } });
    second.close();
    await vi.advanceTimersByTimeAsync(2_000);
    const third = await connect(301);
    expect(third.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 10 } });
  });

  test("a chat whose page was on its way is asked for again", async () => {
    const socket = await connect();
    await socket.answer("chats.list", { change: 10, rows: [{ table: "chat", row: chat }], next: null });
    client.openChat("chat-1");
    socket.close();
    const next = await connect();
    await next.answer("changes.since", { change: 10, rows: [], gone: [], more: false });
    expect(next.requests.at(-1)).toMatchObject({ method: "chat.history", params: { chat_id: "chat-1", before: null } });
  });

  test("a helper that was restarted can have another database, so everything is loaded again", async () => {
    const socket = await connectWithChat();
    socket.close();
    // The number is past the one held, as after an older database was put back and written to.
    const next = await connect(300, "run-2");
    expect(next.requests.at(-1)?.method).toBe("chats.list");
    expect(store.listChats()).toEqual([]);
    await next.answer("chats.list", { change: 300, rows: [{ table: "chat", row: { ...chat, change: 2 } }], next: null });
    expect(next.requests.at(-1)).toMatchObject({ method: "chat.history", params: { chat_id: "chat-1" } });
    expect(store.findChat("chat-1")?.change).toBe(2);
  });
});

describe("a gap in the messages", () => {
  const changed = (change: number, text: string) => ({ method: "changed", params: { change, rows: [{ table: "message", row: { ...message, id: text, position: change, change, text } }] } });
  const texts = () => store.chatRows("chat-1").messages.map(row => row.text);

  test("the changes from before the gap are read first, and those that came meanwhile are kept", async () => {
    const socket = await connectWithChat();
    await socket.say(changed(11, "before"));
    await socket.say({ method: "behind" });
    expect(socket.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 11 } });
    await socket.say(changed(14, "after"));
    expect(texts()).not.toContain("after");
    await socket.answer("changes.since", { change: 13, rows: changed(13, "missed").params.rows, gone: [], more: false });
    expect(texts()).toEqual(["Twice a week", "before", "missed", "after"]);
    socket.close();
    const next = await connect(14);
    expect(next.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 14 } });
  });

  test("a gap during a catch-up is caught up too", async () => {
    const socket = await connectWithChat();
    await socket.say({ method: "behind" });
    await socket.say(changed(12, "early"));
    await socket.say({ method: "behind" });
    await socket.answer("changes.since", { change: 11, rows: [], gone: [], more: false });
    expect(socket.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 11 } });
    await socket.answer("changes.since", { change: 20, rows: changed(15, "missed").params.rows, gone: [], more: false });
    expect(texts()).toContain("missed");
  });

  test("a gap while the chats are loaded for the first time is caught up", async () => {
    const socket = await connect();
    await socket.say({ method: "behind" });
    await socket.answer("chats.list", { change: 10, rows: [{ table: "chat", row: chat }], next: null });
    expect(socket.requests.at(-1)).toMatchObject({ method: "changes.since", params: { change: 10 } });
    await socket.answer("changes.since", { change: 12, rows: [], gone: [], more: false });
    expect(client.status).toBe("ready");
  });
});

test("the agents, the plans, the settings and the summaries count as new when the helper says so, and after a gap that may have held that", async () => {
  const socket = await connectWithChat();
  const versions = () => [client.agentsVersion, client.plansVersion, client.settingsVersion, client.summariesVersion];
  expect(versions()).toEqual([1, 1, 1, 1]);
  await socket.say({ method: "agents_changed" });
  expect(versions()).toEqual([2, 1, 1, 1]);
  await socket.say({ method: "quota_changed" });
  expect(versions()).toEqual([2, 2, 1, 1]);
  await socket.say({ method: "settings_changed" });
  expect(versions()).toEqual([2, 2, 2, 1]);
  await socket.say({ method: "summary_work_changed" });
  expect(versions()).toEqual([2, 2, 2, 2]);
  await socket.say({ method: "behind" });
  expect(versions()).toEqual([3, 3, 3, 3]);
});

test("a prepared chat is not one to show, and nothing is loaded again when it goes", async () => {
  const socket = await connectWithChat();
  await socket.say({ method: "changed", params: { change: 11, rows: [{ table: "chat", row: { ...chat, id: "chat-2", change: 11, origin: "prepared" } }] } });
  expect(store.listChats().map(row => row.id)).toEqual(["chat-1"]);
  const count = socket.requests.length;
  await socket.say({ method: "gone", params: { chat_id: "chat-2", generation: 1, change: 12 } });
  expect(socket.requests).toHaveLength(count);
});

describe("a chat with a new generation", () => {
  const gone = { method: "gone", params: { chat_id: "chat-1", generation: 1, change: 20 } };
  const rebuiltChat = { table: "chat", row: { ...chat, change: 20, generation: 1, queue: [{ id: "prompt-1", text: "Then prune", attachments: [], goes_in: false }] } };
  const rebuiltPage = { change: 20, rows: [{ table: "message", row: { ...message, id: "rebuilt", change: 19 } }], before: null };
  const messageIDs = () => store.chatRows("chat-1").messages.map(row => row.id);

  async function refuse(socket: TestSocket, method: string, code: string): Promise<void> {
    const request = socket.requests.findLast(candidate => candidate.method === method);
    await socket.say({ id: request?.id, error: { code: -32000, message: code, data: { code } } });
  }

  test("keeps what is on screen until its new history is there", async () => {
    const socket = await connectWithChat();
    await socket.say(gone);
    expect(messageIDs()).toEqual(["message-1"]);
    expect(store.findHistory("chat-1")?.status).toBe("ready");
    await socket.say({ method: "changed", params: { change: 20, rows: [rebuiltChat] } });
    await socket.answer("chat.history", rebuiltPage);
    expect(messageIDs()).toEqual(["rebuilt"]);
    expect(socket.requests.at(-1)?.method).toBe("chat.history");
    expect(store.findChat("chat-1")?.queue).toHaveLength(1);
  });

  test("keeps a row that changed after its page was read", async () => {
    const socket = await connectWithChat();
    await socket.say(gone);
    await socket.say({ method: "changed", params: { change: 21, rows: [{ table: "message", row: { ...message, id: "newer", change: 21, position: 2 } }] } });
    await socket.answer("chat.history", rebuiltPage);
    expect(messageIDs()).toEqual(["rebuilt", "newer"]);
  });

  test("that is rebuilt twice has the rows of the last time, whichever page comes first", async () => {
    const socket = await connectWithChat();
    await socket.say(gone);
    const first = socket.requests.at(-1);
    await socket.say({ ...gone, params: { ...gone.params, generation: 2, change: 21 } });
    await socket.answer("chat.history", rebuiltPage);
    await socket.say({ id: first?.id, result: { ...rebuiltPage, rows: [] } });
    expect(messageIDs()).toEqual(["rebuilt"]);
  });

  test("is known by its row after a lost connection, and is loaded again after the last page", async () => {
    const socket = await connectWithChat();
    socket.close();
    const next = await connect(30);
    // The rows of the rebuild come before the new generation, so they are dropped with the old ones.
    await next.answer("changes.since", { change: 19, rows: rebuiltPage.rows, gone: [], more: true });
    await next.answer("changes.since", { change: 20, rows: [rebuiltChat], gone: [], more: true });
    expect(next.requests.at(-1)?.method).toBe("changes.since");
    await next.answer("changes.since", { change: 30, rows: [], gone: [], more: false });
    await next.answer("chat.history", rebuiltPage);
    expect(messageIDs()).toEqual(["rebuilt"]);
  });

  test("that is not open gets its open approval back", async () => {
    const approval = {
      ...{ id: "approval-1", change: 7, turn_id: "turn-1", chat_id: "chat-1", position: 2, tool_call_id: null, subagent_title: null, asked_at: 0, answered_at: null },
      ...{ kind: "execute", title: "ls", command: "ls", locations: [], options: [], answer: null, extra: {} },
    };
    const socket = await connect();
    await socket.answer("chats.list", {
      change: 10,
      rows: [
        { table: "chat", row: chat },
        { table: "approval", row: approval },
      ],
      next: null,
    });
    await socket.say(gone);
    socket.close();
    await vi.advanceTimersByTimeAsync(0);
    // The connection was lost before the chat was loaded again, so that is still to do.
    const next = await connect(20);
    await next.answer("changes.since", { change: 20, rows: [rebuiltChat], gone: [], more: false });
    await next.answer("chat.history", { change: 20, rows: [{ table: "approval", row: { ...approval, id: "approval-2", change: 20 } }], before: null });
    expect(store.openRequests("chat-1").map(request => request.row.id)).toEqual(["approval-2"]);
    expect(store.findHistory("chat-1")).toBeUndefined();
  });

  test("that was deleted goes with its own row, also when it was never held", async () => {
    const socket = await connectWithChat();
    await socket.say(gone);
    await refuse(socket, "chat.history", "unknown_chat");
    expect(store.findChat("chat-1")).toBeUndefined();
    expect(report).not.toHaveBeenCalled();

    socket.close();
    const next = await connect(30);
    await next.answer("changes.since", { change: 30, rows: [], gone: [{ chat_id: "chat-2", generation: 1, change: 25 }], more: false });
    await refuse(next, "chat.history", "unknown_chat");
    expect(store.listChats()).toEqual([]);
  });

  test("loads its changes again", async () => {
    const socket = await connectWithChat();
    client.openPart("changes", "chat-1");
    await socket.answer("chat.changes", { change: 10, rows: [] });
    expect(store.findPartStatus("changes", "chat-1")).toBe("ready");
    await socket.say(gone);
    await socket.answer("chat.history", rebuiltPage);
    expect(store.findPartStatus("changes", "chat-1")).toBe("loading");
    await socket.answer("chat.changes", { change: 20, rows: [] });
    expect(store.findPartStatus("changes", "chat-1")).toBe("ready");
  });

  test("loses its artefacts, and the gallery is read again", async () => {
    const artefact = { id: "art", change: 5, chat_id: "chat-1", path: "flow.html", kind: "html", scripts_allowed: false, answers: null, sent_answers: null, created_at: 0 };
    const version = { id: "art-1", change: 6, artefact_id: "art", turn_id: null, position: 1, content_hash: "a".repeat(64), size: 1, seen_at: 0 };
    const socket = await connectWithChat();
    client.openGallery();
    await socket.answer("artefacts.list", { change: 10, rows: [{ table: "artefact", row: artefact }], next: "art" });
    await socket.answer("artefacts.list", { change: 10, rows: [{ table: "artefact_version", row: version }], next: null });
    expect(store.listArtefacts().map(({ row, versions }) => [row.path, versions.length])).toEqual([["flow.html", 1]]);
    await socket.say(gone);
    await refuse(socket, "chat.history", "unknown_chat");
    expect(store.listArtefacts()).toEqual([]);
    await socket.answer("artefacts.list", { change: 20, rows: [], next: null });
    expect(store.galleryStatus).toBe("ready");
  });

  test("doesn't use a page that was asked for before", async () => {
    const socket = await connect();
    await socket.answer("chats.list", { change: 10, rows: [{ table: "chat", row: chat }], next: null });
    client.openChat("chat-1");
    const historyRequest = socket.requests.at(-1);
    await socket.say(gone);
    await socket.answer("chat.history", rebuiltPage);
    await socket.say({ id: historyRequest?.id, result: { change: 10, rows: [{ table: "message", row: message }], before: null } });
    expect(messageIDs()).toEqual(["rebuilt"]);
  });
});

test("a row that is not valid is reported and dropped, and the others are kept", async () => {
  const socket = await connectWithChat();
  const badRow = { ...message, id: "bad", change: 11, position: "third" };
  const goodRow = { ...message, id: "good", change: 11, position: 2 };
  await socket.say({
    method: "changed",
    params: {
      change: 11,
      rows: [
        { table: "message", row: badRow },
        { table: "message", row: goodRow },
      ],
    },
  });
  expect(report).toHaveBeenCalledOnce();
  expect(store.chatRows("chat-1").messages.map(row => row.id)).toEqual(["message-1", "good"]);
});

test("a layout that can't be read counts as none, and the chats are still loaded", async () => {
  const socket = await connect();
  const request = socket.requests.find(({ method }) => method === "layout.get");
  await socket.say({ id: request?.id, result: { layout: { id: "layout", change: 3, layout: "wide" } } });
  await socket.answer("chats.list", { change: 10, rows: [{ table: "chat", row: chat }], next: null });
  expect(store.layout).toBeNull();
  expect(client.status).toBe("ready");
  expect(report).toHaveBeenCalledOnce();
});

describe("a helper that refuses", () => {
  test.each([
    ["wrong_version", "outdated"],
    ["not_signed_in", "signedOut"],
  ])("with %s is not asked again", async (code, status) => {
    const socket = latestSocket();
    socket.open();
    expect(socket.requests[0].params).toEqual({ api_version: API_VERSION, page_secret: pageSecret });
    await socket.say({ id: socket.requests[0].id, error: { code: -32000, message: "Refused", data: { code } } });
    socket.close();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(client.status).toBe(status);
    expect(sockets).toHaveLength(1);
  });

  test("for any other reason is asked again", async () => {
    const socket = latestSocket();
    socket.open();
    await socket.say({ id: socket.requests[0].id, error: { code: -32603, message: "Failed", data: { code: "internal" } } });
    expect(sockets).toHaveLength(2);
  });

  test("the connection to a browser with no cookie means that the user is signed out", async () => {
    isSignedOut.mockResolvedValue(true);
    latestSocket().close();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(client.status).toBe("signedOut");
    expect(sockets).toHaveLength(1);
  });

  test("a connection that is refused by nothing in particular means that the helper can't be reached", async () => {
    latestSocket().close();
    await vi.advanceTimersByTimeAsync(0);
    latestSocket().close();
    await vi.advanceTimersByTimeAsync(0);
    expect(client.status).toBe("unreachable");
    await vi.advanceTimersByTimeAsync(2_000);
    expect(sockets).toHaveLength(3);
  });
});

test("a slow request and a connection that is lost and made again are noted, and a quick start is not", async () => {
  const socket = await connectWithChat();
  expect(note).not.toHaveBeenCalled();

  const asked = client.request("usage.get", {});
  await vi.advanceTimersByTimeAsync(1_500);
  await socket.answer("usage.get", { quota: [], chat: null });
  await asked;
  expect(note).toHaveBeenLastCalledWith({ kind: "slow_request", method: "usage.get", milliseconds: 1_500 });

  // Nothing came since the start, and the page gives up after 15 seconds.
  await vi.advanceTimersByTimeAsync(13_500);
  expect(note).toHaveBeenLastCalledWith({ kind: "socket_closed", code: 4000 });
  await vi.advanceTimersByTimeAsync(3_000);
  const second = await connect();
  await second.answer("changes.since", { change: 10, rows: [], gone: [], more: false });
  expect(note).toHaveBeenLastCalledWith({ kind: "socket_back", after_milliseconds: 3_000 });
});
