import type { ErrorSource } from "$lib/generated/api";
import { envelope } from "$lib/messages/envelope";

/** The helper answered a request with an error. `code` names the problem, when the helper gave it a name. */
export class RequestError extends Error {
  override name = "RequestError";

  constructor(
    message: string,
    readonly code?: string
  ) {
    super(message);
  }
}

/** The connection ended before the helper answered. When the request `wasSent`, the helper may have acted on it. */
export class ConnectionLostError extends Error {
  override name = "ConnectionLostError";

  constructor(
    message: string,
    readonly wasSent = false
  ) {
    super(message);
  }
}

/** Says what the page went on without. `problem` and `detail` can hold text of a chat, and `from` can't. */
export type Report = (from: ErrorSource, problem: string, detail: unknown) => void;

/** What a browser gives for a connection that ended with no word. */
const endedWithNoWord = 1006;

interface PendingRequest {
  resolve: (result: unknown) => void;
  reject: (error: Error) => void;
}

interface RpcSocketOptions {
  socket: WebSocket;
  onOpen: () => void;
  onNotification: (method: string, params: unknown) => void;
  /** `wasOpen` is false when the connection was never made. */
  onClose: (wasOpen: boolean, code: number) => void;
  report: Report;
}

function parseJSON(text: unknown): unknown {
  if (typeof text !== "string") return undefined;
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** JSON-RPC 2.0 over one WebSocket. It is used once: a new connection gets a new one. */
export class RpcSocket {
  private readonly pending = new Map<number | string | null, PendingRequest>();
  private nextID = 1;
  private isOpen = false;
  private isClosed = false;

  constructor(private readonly options: RpcSocketOptions) {
    const { socket } = options;
    socket.addEventListener("open", () => {
      if (this.isClosed) return;
      this.isOpen = true;
      options.onOpen();
    });
    socket.addEventListener("message", event => {
      if (!this.isClosed) this.receive(event.data);
    });
    socket.addEventListener("close", event => this.close(event.code));
  }

  request(method: string, params: object): Promise<unknown> {
    // A socket that starts to close says so only once it is closed, and until then it drops what it is given.
    const { readyState } = this.options.socket;
    const isClosing = readyState === WebSocket.CLOSING || readyState === WebSocket.CLOSED;
    if (!this.isOpen || this.isClosed || isClosing) return Promise.reject(new ConnectionLostError(method));
    const id = this.nextID++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.options.socket.send(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    });
  }

  /** A socket can look open long after the other end is gone, so this ends it at once and doesn't wait for the browser to agree. */
  close(code = endedWithNoWord): void {
    if (this.isClosed) return;
    this.isClosed = true;
    this.options.socket.close();
    for (const request of this.pending.values()) request.reject(new ConnectionLostError("The connection closed", true));
    this.pending.clear();
    this.options.onClose(this.isOpen, code);
  }

  private receive(data: unknown): void {
    const message = envelope.safeParse(parseJSON(data));
    if (!message.success) {
      this.options.report("a message of the helper is not valid", "A message from the helper is not valid", message.error);
      return;
    }
    if ("method" in message.data) {
      this.options.onNotification(message.data.method, message.data.params);
      return;
    }
    const request = this.pending.get(message.data.id);
    if (!request) return;
    this.pending.delete(message.data.id);
    if ("error" in message.data) request.reject(new RequestError(message.data.error.message, message.data.error.data?.code));
    else request.resolve(message.data.result);
  }
}
