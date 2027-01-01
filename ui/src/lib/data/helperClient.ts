import type { z } from "zod";
import { API_VERSION, type PageEvent } from "$lib/generated/api";
import { replySchemas, type MethodName, type ParamsOf, type ReplyOf } from "$lib/messages/methods";
import { changedMessage, goneMessage, streamMessage } from "$lib/messages/notifications";
import { drawnTables, tableRow, type TableRow, type uncheckedRow } from "$lib/messages/rows";
import { featureMethods, type Feature } from "./features";
import { hasCode } from "./problems";
import { Listeners } from "./listeners";
import { chatParts, type ChatPart, type RowStore } from "./rowStore";
import { ConnectionLostError, RpcSocket, type Report } from "./rpcSocket";

const chatsPerPage = 100;
const rowsPerPage = 60;
const changesPerPage = 200;
const artefactsPerPage = 100;

const heartbeatLimit = 15_000;
const retryDelay = 2_000;
const slowRequest = 1_000;
const slowOpening = 2_000;
/** One is about the log itself, and Windows is asked for the other. */
const unmeasured: ReadonlySet<MethodName> = new Set(["page.log", "report.get"]);
/** What the log has for a connection that this page gave up, because nothing came any more. */
const silentCode = 4000;

/**
 * - `outdated`: the helper speaks another version of the API. The page is older, and has to be loaded again, or the helper is older, and has to be restarted.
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
  report: Report;
  /** Told of what is slow, and of a connection that is lost and made again. */
  note: (event: PageEvent) => void;
}

/** Keeps a row store in step with the helper: it connects, loads, follows changes and catches up after a lost connection. */
export class HelperClient {
  private readonly store: RowStore;
  private readonly listeners = new Listeners();
  private connection: RpcSocket | null = null;
  private currentStatus: ConnectionStatus = "connecting";
  private lastHeartbeat = 0;
  private failedAttempts = 0;
  /** When the last connection was lost, until there is another one. */
  private lostAt: number | null = null;
  private connectionCount = 0;
  /** How often the helper has said that its list of agents is new. */
  private agentNews = 0;
  /** How often it has said that the figures of a plan are new. */
  private planNews = 0;
  /** How often it has said that the settings or the MCP servers are new. */
  private settingsNews = 0;
  /** How often it has said that the summaries that are being written are others. */
  private summaryNews = 0;
  private isStopped = false;
  private heartbeatTimer: ReturnType<typeof setInterval> | undefined;
  private retryTimer: ReturnType<typeof setTimeout> | undefined;

  /** The run of the helper that the rows came from. */
  private runID: string | null = null;
  private helperVersion: string | null = null;
  /** The methods that the helper answers. */
  private methods: ReadonlySet<string> = new Set();
  private hasChatList = false;
  /** Every change up to this number is in the store. */
  private syncedChange = 0;
  /** While older changes are still being read, newer messages are held back, because a newer one doesn't mean everything before it is in. */
  private isSynchronising = false;
  private heldMessages: HeldMessage[] = [];
  /** The helper left messages out since the last catch-up started. */
  private isBehind = false;
  private readonly openedChats = new Set<string>();
  /** The chats with a new generation whose rows are not loaded again yet. */
  private readonly rebuiltChats = new Set<string>();
  /** The newest reload of each chat that is under way. */
  private readonly reloads = new Map<string, symbol>();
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

  /**
   * The number of the connection that is ready, from 1, and 0 while none is. A connection that is lost and made again at once leaves the
   * status as it was, and this number is then another one.
   */
  get readyConnection(): number {
    return this.currentStatus === "ready" ? this.connectionCount : 0;
  }

  /** Another number each time the list of agents has to be read again, and 0 while no connection is ready. */
  get agentsVersion(): number {
    return this.currentStatus === "ready" ? this.connectionCount + this.agentNews : 0;
  }

  /** The same for the figures of the plans. */
  get plansVersion(): number {
    return this.currentStatus === "ready" ? this.connectionCount + this.planNews : 0;
  }

  /** The same for the settings and the MCP servers. */
  get settingsVersion(): number {
    return this.currentStatus === "ready" ? this.connectionCount + this.settingsNews : 0;
  }

  /** The same for the summaries that are being written. */
  get summariesVersion(): number {
    return this.currentStatus === "ready" ? this.connectionCount + this.summaryNews : 0;
  }

  /** The version of jdesk. Null until the helper has answered once. */
  get version(): string | null {
    return this.helperVersion;
  }

  /** Whether the helper has this part. False until it has answered once. */
  offers(feature: Feature): boolean {
    return this.methods.has(featureMethods[feature]);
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
      if (!(error instanceof ConnectionLostError)) this.options.report("an older page of a chat could not be loaded", "An older page of the chat could not be loaded", error);
    }
  }

  /** Sends a request and checks its reply. It fails at once while there is no connection. */
  async request<Name extends MethodName>(method: Name, params: ParamsOf<Name>): Promise<ReplyOf<Name>> {
    if (!this.connection) throw new ConnectionLostError(method);
    const schema: z.ZodType<unknown> = replySchemas[method];
    const start = performance.now();
    const reply = await this.connection.request(method, params);
    const milliseconds = Math.round(performance.now() - start);
    if (milliseconds > slowRequest && !unmeasured.has(method)) this.options.note({ kind: "slow_request", method, milliseconds });
    return schema.parse(reply) as ReplyOf<Name>;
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
      onClose: (wasOpen, code) => {
        if (this.connection !== connection) return;
        this.connection = null;
        if (wasOpen) this.noteLost(code);
        if (wasOpen) this.reconnect();
        else void this.checkSignIn();
      },
      report: this.options.report,
    });
    this.connection = connection;
  }

  private noteLost(code: number): void {
    this.lostAt ??= performance.now();
    this.options.note({ kind: "socket_closed", code });
  }

  private noteReady(isOpening: boolean): void {
    const now = performance.now();
    if (isOpening && now > slowOpening) this.options.note({ kind: "slow_opening", milliseconds: Math.round(now) });
    if (this.lostAt !== null) this.options.note({ kind: "socket_back", after_milliseconds: Math.round(now - this.lostAt) });
    this.lostAt = null;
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
    this.connection.close(silentCode);
  }

  private async synchronise(connection: RpcSocket): Promise<void> {
    this.isSynchronising = true;
    this.heldMessages = [];
    this.isBehind = false;
    try {
      const hello = await this.greet();
      if (!hello) return;
      this.helperVersion = hello.version;
      this.methods = new Set(hello.methods);
      this.listeners.notify();
      // An older database can have been put back while the helper was stopped, so nothing held from another run can be trusted.
      if (hello.run_id !== this.runID) {
        this.store.clear();
        this.rebuiltChats.clear();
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
      this.failedAttempts = 0;
      this.noteReady(this.connectionCount === 0);
      this.connectionCount += 1;
      this.currentStatus = "ready";
      this.listeners.notify();
      this.loadWanted();
      this.carryOn();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("the chats could not be loaded", "The chats could not be loaded", error);
      connection.close();
    } finally {
      this.isSynchronising = false;
    }
  }

  /** Returns null when the helper refuses this version of the interface, or this browser. */
  private async greet(): Promise<ReplyOf<"hello"> | null> {
    try {
      return await this.request("hello", { api_version: API_VERSION, page_secret: this.options.readSecret() });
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
      const { layout } = await this.request("layout.get", {});
      this.store.setLayout(layout);
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report("the layout could not be loaded", "The layout could not be loaded", error);
      this.store.setLayout(null);
    }
  }

  private async loadChatList(): Promise<void> {
    let after: string | null = null;
    do {
      const page: ReplyOf<"chats.list"> = await this.request("chats.list", { after, limit: chatsPerPage });
      this.store.apply(this.readRows(page.rows));
      after = page.next;
    } while (after !== null);
  }

  /** Reads every change after the last one held, and again when messages were left out meanwhile. */
  private async catchUp(): Promise<void> {
    let hasMore = true;
    while (hasMore) {
      this.isBehind = false;
      const page = await this.request("changes.since", { change: this.syncedChange, limit: changesPerPage });
      const rows = this.readRows(page.rows);
      this.noteRebuilt(rows);
      for (const { chat_id: chatID } of page.gone) if (this.isKnown(chatID)) this.rebuiltChats.add(chatID);
      this.store.apply(rows);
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
      this.carryOn();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("the missed changes could not be loaded", "The missed changes could not be loaded", error);
      connection.close();
    } finally {
      this.isSynchronising = false;
    }
  }

  /** A chat that was only prepared is not, so nothing has to be loaded again when it goes. */
  private isKnown(chatID: string): boolean {
    return this.store.findChat(chatID) !== undefined || this.openedChats.has(chatID);
  }

  private noteRebuilt(rows: TableRow[]): void {
    for (const { table, row } of rows) {
      if (table === "chat" && row.generation > (this.store.findChat(row.id)?.generation ?? 0)) this.rebuiltChats.add(row.id);
    }
  }

  /** Loads the rebuilt chats again, now that every older change is in, and takes the messages that were held back in the order they came. */
  private carryOn(): void {
    this.isSynchronising = false;
    if (this.rebuiltChats.size > 0) void this.reloadChats([...this.rebuiltChats]);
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
      const page = await this.request(`chat.${part}`, { chat_id: chatID });
      // The chat was dropped meanwhile, so its rows may no longer exist.
      if (!this.store.findPartStatus(part, chatID)) return;
      this.store.apply(this.readRows(page.rows));
      this.store.setPartStatus(part, chatID, "ready");
    } catch (error) {
      // A chat that was deleted goes when its history is asked for.
      if (error instanceof ConnectionLostError || hasCode(error, "unknown_chat")) return;
      this.options.report("a part of a chat could not be loaded", `The ${part} of the chat could not be loaded`, error);
      this.store.setPartStatus(part, chatID, "failed");
    }
  }

  private async loadGallery(): Promise<void> {
    this.store.setGalleryStatus("loading");
    try {
      let after: string | null = null;
      do {
        const page: ReplyOf<"artefacts.list"> = await this.request("artefacts.list", { after, limit: artefactsPerPage });
        // A chat was dropped meanwhile, so the gallery is read again from the start.
        if (!this.store.galleryStatus) return;
        this.store.apply(this.readRows(page.rows));
        after = page.next;
      } while (after !== null);
      this.store.setGalleryStatus("ready");
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      this.options.report("the artefacts could not be loaded", "The artefacts could not be loaded", error);
      this.store.setGalleryStatus("failed");
    }
  }

  private async loadNewestPage(chatID: string): Promise<void> {
    try {
      await this.loadPage(chatID, null);
    } catch (error) {
      if (error instanceof ConnectionLostError) return;
      if (hasCode(error, "unknown_chat")) {
        this.forgetChat(chatID);
        return;
      }
      this.options.report("a chat could not be loaded", "The chat could not be loaded", error);
      if (this.openedChats.has(chatID)) this.store.setHistory(chatID, { status: "failed", before: null });
    }
  }

  private async loadPage(chatID: string, before: number | null): Promise<void> {
    const historyAtStart = this.store.findHistory(chatID);
    const page = await this.request("chat.history", { chat_id: chatID, before, limit: rowsPerPage });
    // The chat was dropped or loaded again while this page was on its way, so the page may hold rows that no longer exist.
    if (this.store.findHistory(chatID) !== historyAtStart) return;
    this.store.apply(this.readRows(page.rows));
    // Of a chat that is not open, the store keeps only what the Desk and the gallery show.
    if (historyAtStart) this.store.setHistory(chatID, { status: "ready", before: page.before });
  }

  private receive(method: string, params: unknown): void {
    if (this.isSynchronising && ["changed", "stream", "gone"].includes(method)) {
      this.heldMessages.push({ method, params });
      return;
    }
    switch (method) {
      case "behind":
        // The news about any of these may be among what was left out.
        this.noteNews({ ofAgents: true, ofPlans: true, ofSettings: true, ofSummaries: true });
        void this.closeGap();
        return;
      case "agents_changed":
        this.noteNews({ ofAgents: true });
        return;
      case "quota_changed":
        this.noteNews({ ofPlans: true });
        return;
      case "settings_changed":
        this.noteNews({ ofSettings: true });
        return;
      case "summary_work_changed":
        this.noteNews({ ofSummaries: true });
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
        if (gone && this.isKnown(gone.chat_id)) void this.reloadChats([gone.chat_id]);
        return;
      }
      default:
        this.options.report("a message of the helper is not valid", "The helper sent an unknown message", method);
    }
  }

  private noteNews({ ofAgents, ofPlans, ofSettings, ofSummaries }: { ofAgents?: true; ofPlans?: true; ofSettings?: true; ofSummaries?: true }): void {
    if (ofAgents) this.agentNews += 1;
    if (ofPlans) this.planNews += 1;
    if (ofSettings) this.settingsNews += 1;
    if (ofSummaries) this.summaryNews += 1;
    this.listeners.notify();
  }

  private receiveChanged(params: unknown): void {
    const changed = this.check("changed", changedMessage, params);
    if (!changed || changed.change <= this.syncedChange) return;
    this.store.apply(this.readRows(changed.rows));
    this.syncedChange = changed.change;
  }

  /**
   * Loads chats again that were rebuilt or deleted. A chat stays noted until all of it is in, so a lost connection doesn't leave it half
   * loaded.
   */
  private async reloadChats(chatIDs: string[]): Promise<void> {
    for (const chatID of chatIDs) this.rebuiltChats.add(chatID);
    try {
      for (const chatID of chatIDs) {
        await this.reloadChat(chatID);
        this.rebuiltChats.delete(chatID);
      }
      this.loadWanted();
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) this.options.report("a chat could not be loaded", "A chat could not be loaded again", error);
    }
  }

  /** Puts the newest page in the place of what is held of the chat, except what changed after the page was read. That comes before the page. */
  private async reloadChat(chatID: string): Promise<void> {
    const reload = Symbol(chatID);
    this.reloads.set(chatID, reload);
    try {
      const page = await this.request("chat.history", { chat_id: chatID, before: null, limit: rowsPerPage });
      // The chat was rebuilt once more meanwhile, so the page may hold rows that no longer exist.
      if (this.reloads.get(chatID) !== reload) return;
      this.store.dropChatRows(chatID, page.change);
      if (this.openedChats.has(chatID)) this.store.setHistory(chatID, { status: "ready", before: page.before });
      this.store.apply(this.readRows(page.rows));
    } catch (error) {
      if (!hasCode(error, "unknown_chat")) throw error;
      this.forgetChat(chatID);
    } finally {
      if (this.reloads.get(chatID) === reload) this.reloads.delete(chatID);
    }
  }

  /** Takes out a chat that was deleted. */
  private forgetChat(chatID: string): void {
    this.openedChats.delete(chatID);
    for (const part of chatParts) this.wantedParts[part].delete(chatID);
    this.store.removeChat(chatID);
  }

  private check<Message>(method: string, schema: z.ZodType<Message>, params: unknown): Message | undefined {
    const message = schema.safeParse(params);
    if (message.success) return message.data;
    this.options.report("a message of the helper is not valid", `A "${method}" message from the helper is not valid`, message.error);
    return undefined;
  }

  /** Checks each row by itself, so one that is not valid doesn't take the others with it. */
  private readRows(entries: z.infer<typeof uncheckedRow>[]): TableRow[] {
    const rows: TableRow[] = [];
    for (const entry of entries) {
      if (!drawnTables.has(entry.table)) continue;
      const row = tableRow.safeParse(entry);
      if (row.success) rows.push(row.data);
      else this.options.report("a row of the helper is not valid", `A "${entry.table}" row from the helper is not valid`, row.error);
    }
    return rows;
  }
}
