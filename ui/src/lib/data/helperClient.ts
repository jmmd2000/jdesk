import type { z } from "zod";
import { API_VERSION } from "$lib/messages/apiVersion";
import { changedMessage, goneMessage, streamMessage } from "$lib/messages/notifications";
import { artefactsListReply, changesSinceReply, chatHistoryReply, chatPartReply, chatsListReply, helloReply, layoutGetReply } from "$lib/messages/replies";
import { drawnTables, tableRow, type TableRow, type uncheckedRow } from "$lib/messages/rows";
import { hasCode } from "./problems";
import { Listeners } from "./listeners";
import { chatParts, type ChatPart, type RowStore } from "./rowStore";
import { ConnectionLostError, RpcSocket } from "./rpcSocket";

const chatsPerPage = 100;
const rowsPerPage = 60;
const changesPerPage = 200;
const artefactsPerPage = 100;

const heartbeatLimit = 15_000;
const retryDelay = 2_000;

/**
 * - `outdated`: the helper speaks another version of the API, so the page has to be loaded again.
 * - `signedOut`: the helper doesn't know this browser, so the user has to sign in again.
 */
export type ConnectionStatus = "connecting" | "ready" | "unreachable" | "outdated" | "signedOut";

interface HeldMessage {
  method: string;
  params: unknown;
}

interface HelperClientOptions {
  store: RowStore;
  createSocket: () => WebSocket;
  /** The secret of the page's sign-in, or null when it has none. */
  readSecret: () => string | null;
  /** Asked when a connection was refused, because the page can't see the reason. */
  isSignedOut: () => Promise<boolean>;
  report: (problem: string, detail: unknown) => void;
}

/** Keeps a row store in step with the helper: it connects, loads, follows changes and catches up after a lost connection. */
export class HelperClient {
  private readonly store: RowStore;
  private readonly listeners = new Listeners();
  private connection: RpcSocket | null = null;
  private currentStatus: ConnectionStatus = "connecting";
  private lastHeartbeat = 0;
  private failedAttempts = 0;
  private isStopped = false;
  private heartbeatTimer: ReturnType<typeof setInterval> | undefined;
  private retryTimer: ReturnType<typeof setTimeout> | undefined;

  /** The run of the helper that the rows came from. */
  private runID: string | null = null;
  private hasChatList = false;
  /** Every change up to this number is in the store. */
  private syncedChange = 0;
  /** While older changes are still being read, newer messages are held back, because a newer one doesn't mean everything before it is in. */
  private isSynchronising = false;
  private heldMessages: HeldMessage[] = [];
  /** The helper left messages out since the last catch-up started. */
  private isBehind = false;
  private readonly openedChats = new Set<string>();
  /** The chats that each part is wanted of. */
  private readonly wantedParts: Record<ChatPart, Set<string>> = { changes: new Set(), artefacts: new Set(), subagents: new Set() };
  private isGalleryWanted = false;
  private readonly loadingOlder = new Map<string, Promise<void>>();

  constructor(private readonly options: HelperClientOptions) {
    this.store = options.store;
  }

  get status(): ConnectionStatus {
    return this.currentStatus;
  }

  subscribe(callback: () => void): () => void {
    return this.listeners.add(callback);
  }

  start(): void {
    this.isStopped = false;
    this.heartbeatTimer = setInterval(() => this.checkHeartbeat(), 1_000);
    this.connect();
  }

  stop(): void {
    this.isStopped = true;
    clearInterval(this.heartbeatTimer);
    clearTimeout(this.retryTimer);
    const connection = this.connection;
    this.connection = null;
    connection?.close();
  }

  /** Loads a chat's newest page, unless it is held already. */
  openChat(chatID: string): void {
    this.openedChats.add(chatID);
    const history = this.store.findHistory(chatID);
    if (history && history.status !== "failed") return;
    this.store.setHistory(chatID, { status: "loading", before: null });
    if (this.currentStatus === "ready") void this.loadNewestPage(chatID);
  }

  /** Opens a chat and loads the whole of one part, unless it is held already. */
  openPart(part: ChatPart, chatID: string): void {
    this.openChat(chatID);
    this.wantedParts[part].add(chatID);
    if (this.store.findPartStatus(part, chatID) === "failed") this.store.setPartStatus(part, chatID, "loading");
    else if (this.store.findPartStatus(part, chatID)) return;
    if (this.currentStatus === "ready") void this.loadPart(part, chatID);
  }

  /** Loads the artefacts of every chat, unless they are held already. */
  openGallery(): void {
    this.isGalleryWanted = true;
    if (this.store.galleryStatus && this.store.galleryStatus !== "failed") return;
    if (this.currentStatus === "ready") void this.loadGallery();
  }

  /** Loads the page before the oldest one held. Asking again while it is on its way waits for the same page. */
  loadOlder(chatID: string): Promise<void> {
    const underway = this.loadingOlder.get(chatID);
    if (underway) return underway;
    const loading = this.loadOlderPage(chatID).finally(() => this.loadingOlder.delete(chatID));
    this.loadingOlder.set(chatID, loading);
    return loading;
  }

  private async loadOlderPage(chatID: string): Promise<void> {
    const history = this.store.findHistory(chatID);
    if (history?.status !== "ready" || history.before === null) return;
    try {
      await this.loadPage(chatID, history.before);
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("An older page of the chat could not be loaded", error);
    }
  }

  /** Sends a request and checks its reply. It fails at once while there is no connection. */
  async request<Reply>(method: string, params: object, schema: z.ZodType<Reply>): Promise<Reply> {
    if (!this.connection) throw new ConnectionLostError(method);
    return schema.parse(await this.connection.request(method, params));
  }

  private setStatus(status: ConnectionStatus): void {
    if (status === this.currentStatus) return;
    this.currentStatus = status;
    this.listeners.notify();
  }

  private connect(): void {
    this.lastHeartbeat = Date.now();
    const connection: RpcSocket = new RpcSocket({
      socket: this.options.createSocket(),
      onOpen: () => void this.synchronise(connection),
      onNotification: (method, params) => this.receive(method, params),
      onClose: wasOpen => {
        if (this.connection !== connection) return;
        this.connection = null;
        if (wasOpen) this.reconnect();
        else void this.checkSignIn();
      },
      report: this.options.report,
    });
    this.connection = connection;
  }

  private async checkSignIn(): Promise<void> {
    const isSignedOut = await this.options.isSignedOut();
    if (this.isStopped) return;
    if (isSignedOut) this.giveUp("signedOut");
    else this.reconnect();
  }

  /** Connecting again would not help until the user has done something. */
  private giveUp(status: "outdated" | "signedOut"): void {
    this.stop();
    this.setStatus(status);
  }

  /** The first new attempt is made at once, and the interface says nothing unless it fails too. */
  private reconnect(): void {
    this.failedAttempts += 1;
    if (this.failedAttempts === 1) {
      this.connect();
      return;
    }
    this.setStatus("unreachable");
    this.retryTimer = setTimeout(() => this.connect(), retryDelay);
  }

  private checkHeartbeat(): void {
    if (!this.connection || Date.now() - this.lastHeartbeat < heartbeatLimit) return;
    this.setStatus("unreachable");
    this.connection.close();
  }

  private async synchronise(connection: RpcSocket): Promise<void> {
    this.isSynchronising = true;
    this.heldMessages = [];
    this.isBehind = false;
    try {
      const hello = await this.greet();
      if (!hello) return;
      // An older database can have been put back while the helper was stopped, so nothing held from another run can be trusted.
      if (hello.run_id !== this.runID) {
        this.store.clear();
        this.hasChatList = false;
        this.runID = hello.run_id;
      }
      if (this.store.layout === undefined) void this.loadLayout();
      if (this.hasChatList) {
        await this.catchUp();
      } else {
        this.syncedChange = hello.change;
        await this.loadChatList();
        this.hasChatList = true;
        if (this.isBehind) await this.catchUp();
      }
      this.releaseMessages();
      this.failedAttempts = 0;
      this.setStatus("ready");
      this.loadWanted();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("The chats could not be loaded", error);
      connection.close();
    } finally {
      this.isSynchronising = false;
    }
  }

  /** Returns null when the helper refuses this version of the interface, or this browser. */
  private async greet(): Promise<z.infer<typeof helloReply> | null> {
    try {
      return await this.request("hello", { api_version: API_VERSION, page_secret: this.options.readSecret() }, helloReply);
    } catch (error) {
      if (hasCode(error, "not_signed_in")) this.giveUp("signedOut");
      else if (hasCode(error, "wrong_version")) this.giveUp("outdated");
      else throw error;
      return null;
    }
  }

  /** Runs beside the chat list. The chats are of use without it, so a layout that can't be read counts as none. */
  private async loadLayout(): Promise<void> {
    try {
      const { layout } = await this.request("layout.get", {}, layoutGetReply);
      this.store.setLayout(layout);
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report("The layout could not be loaded", error);
      this.store.setLayout(null);
    }
  }

  private async loadChatList(): Promise<void> {
    let after: string | null = null;
    do {
      const page: z.infer<typeof chatsListReply> = await this.request("chats.list", { after, limit: chatsPerPage }, chatsListReply);
      this.store.apply(this.readRows(page.rows));
      after = page.next;
    } while (after !== null);
  }

  /** Reads every change after the last one held, and again when messages were left out meanwhile. */
  private async catchUp(): Promise<void> {
    let hasMore = true;
    while (hasMore) {
      this.isBehind = false;
      const page = await this.request("changes.since", { change: this.syncedChange, limit: changesPerPage }, changesSinceReply);
      for (const chatID of page.gone) this.store.dropChat(chatID);
      this.store.apply(this.readRows(page.rows));
      if (page.gone.length > 0) await this.loadChatList();
      this.syncedChange = page.change;
      hasMore = page.more || this.isBehind;
    }
  }

  /** The helper left messages out, so the changes in them are read before any newer one is applied. */
  private async closeGap(): Promise<void> {
    this.isBehind = true;
    const { connection } = this;
    if (this.isSynchronising || !connection) return;
    this.isSynchronising = true;
    try {
      await this.catchUp();
      this.releaseMessages();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("The missed changes could not be loaded", error);
      connection.close();
    } finally {
      this.isSynchronising = false;
    }
  }

  /** Takes the messages that were held back, in the order they came. */
  private releaseMessages(): void {
    this.isSynchronising = false;
    const messages = this.heldMessages;
    this.heldMessages = [];
    for (const { method, params } of messages) this.receive(method, params);
  }

  /** Loads what was asked for and is not held, such as a chat opened while there was no connection. */
  private loadWanted(): void {
    for (const chatID of this.openedChats) {
      if (this.store.findHistory(chatID)?.status === "ready") continue;
      this.store.setHistory(chatID, { status: "loading", before: null });
      void this.loadNewestPage(chatID);
    }
    for (const part of chatParts) {
      for (const chatID of this.wantedParts[part]) {
        if (this.store.findPartStatus(part, chatID) !== "ready") void this.loadPart(part, chatID);
      }
    }
    if (this.isGalleryWanted && this.store.galleryStatus !== "ready") void this.loadGallery();
  }

  private async loadPart(part: ChatPart, chatID: string): Promise<void> {
    this.store.setPartStatus(part, chatID, "loading");
    try {
      const page = await this.request(`chat.${part}`, { chat_id: chatID }, chatPartReply);
      // The chat was dropped meanwhile, so its rows may no longer exist.
      if (!this.store.findPartStatus(part, chatID)) return;
      this.store.apply(this.readRows(page.rows));
      this.store.setPartStatus(part, chatID, "ready");
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report(`The ${part} of the chat could not be loaded`, error);
      this.store.setPartStatus(part, chatID, "failed");
    }
  }

  private async loadGallery(): Promise<void> {
    this.store.setGalleryStatus("loading");
    try {
      let after: string | null = null;
      do {
        const page: z.infer<typeof artefactsListReply> = await this.request("artefacts.list", { after, limit: artefactsPerPage }, artefactsListReply);
        // A chat was dropped meanwhile, so the gallery is read again from the start.
        if (!this.store.galleryStatus) return;
        this.store.apply(this.readRows(page.rows));
        after = page.next;
      } while (after !== null);
      this.store.setGalleryStatus("ready");
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report("The artefacts could not be loaded", error);
      this.store.setGalleryStatus("failed");
    }
  }

  private async loadNewestPage(chatID: string): Promise<void> {
    try {
      await this.loadPage(chatID, null);
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report("The chat could not be loaded", error);
      this.store.setHistory(chatID, { status: "failed", before: null });
    }
  }

  private async loadPage(chatID: string, before: number | null): Promise<void> {
    const historyAtStart = this.store.findHistory(chatID);
    const page = await this.request("chat.history", { chat_id: chatID, before, limit: rowsPerPage }, chatHistoryReply);
    // The chat was dropped or loaded again while this page was on its way, so the page may hold rows that no longer exist.
    if (this.store.findHistory(chatID) !== historyAtStart) return;
    this.store.apply(this.readRows(page.rows));
    this.store.setHistory(chatID, { status: "ready", before: page.before });
  }

  private receive(method: string, params: unknown): void {
    if (this.isSynchronising && ["changed", "stream", "gone"].includes(method)) {
      this.heldMessages.push({ method, params });
      return;
    }
    switch (method) {
      case "behind":
        void this.closeGap();
        return;
      case "heartbeat":
        this.lastHeartbeat = Date.now();
        return;
      case "changed":
        return this.receiveChanged(params);
      case "stream": {
        const stream = this.check(method, streamMessage, params);
        if (stream) this.store.applyStream(stream);
        return;
      }
      case "gone": {
        const gone = this.check(method, goneMessage, params);
        if (gone) void this.reloadChat(gone.chat_id);
        return;
      }
      default:
        this.options.report("The helper sent an unknown message", method);
    }
  }

  private receiveChanged(params: unknown): void {
    const changed = this.check("changed", changedMessage, params);
    if (!changed || changed.change <= this.syncedChange) return;
    this.store.apply(this.readRows(changed.rows));
    this.syncedChange = changed.change;
  }

  /** A chat that was rebuilt comes back with the list. One that was deleted doesn't. */
  private async reloadChat(chatID: string): Promise<void> {
    this.store.dropChat(chatID);
    try {
      await this.loadChatList();
      if (!this.store.findChat(chatID)) {
        this.openedChats.delete(chatID);
        for (const part of chatParts) this.wantedParts[part].delete(chatID);
      }
      this.loadWanted();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("The chats could not be loaded", error);
    }
  }

  private check<Message>(method: string, schema: z.ZodType<Message>, params: unknown): Message | undefined {
    const message = schema.safeParse(params);
    if (message.success) return message.data;
    this.options.report(`A "${method}" message from the helper is not valid`, message.error);
    return undefined;
  }

  /** Checks each row by itself, so one that is not valid doesn't take the others with it. */
  private readRows(entries: z.infer<typeof uncheckedRow>[]): TableRow[] {
    const rows: TableRow[] = [];
    for (const entry of entries) {
      if (!drawnTables.has(entry.table)) continue;
      const row = tableRow.safeParse(entry);
      if (row.success) rows.push(row.data);
      else this.options.report(`A "${entry.table}" row from the helper is not valid`, row.error);
    }
    return rows;
  }
}
