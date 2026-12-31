import { createSubscriber } from "svelte/reactivity";
import { version as build } from "$app/environment";
import type { Feature } from "$lib/data/features";
import { HelperActions } from "$lib/data/helperActions";
import { HelperClient } from "$lib/data/helperClient";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { RowStore } from "$lib/data/rowStore";
import { isSignedOut, readPageSecret } from "$lib/data/signIn";
import { describeError, pageKind, readBrowser } from "$lib/pageLog/pageLines";
import { PageLog } from "$lib/pageLog/pageLog";

const store = new RowStore();
const client = new HelperClient({
  store,
  createSocket: () => new WebSocket(new URL("/api", location.href)),
  readSecret: readPageSecret,
  isSignedOut,
  report: (from, problem, detail) => {
    console.error(problem, detail);
    pageLog.note(describeError(from, detail));
  },
  note: event => pageLog.note(event),
});

/** Which page this is, for the helper's log. */
export const pageSource = { build, browser: readBrowser(navigator.userAgent) };

/** What went wrong in this page, on its way to the helper's log. */
export const pageLog = new PageLog({
  readPage: () => pageKind(location.pathname),
  send: async lines => {
    // The first message of a connection has to be `hello`.
    if (client.readyConnection === 0 || !client.offers("pageLog")) throw new ConnectionLostError("page.log");
    await client.request("page.log", { source: pageSource, lines });
  },
});

let flushedConnection = 0;
client.subscribe(() => {
  if (client.readyConnection === flushedConnection) return;
  flushedConnection = client.readyConnection;
  if (flushedConnection > 0) void pageLog.flush();
});

const watchRows = createSubscriber(update => store.subscribe(update));
const watchStatus = createSubscriber(update => client.subscribe(update));

/** The helper's rows and the connection's state, for components. A component that reads one is drawn again when it changes. */
export const helper = {
  get status() {
    watchStatus();
    return client.status;
  },
  /** An effect that reads something from the helper reads this first, so it runs again on each new connection. */
  get readyConnection() {
    watchStatus();
    return client.readyConnection;
  },
  /** An effect that reads the list of agents reads this first, so it runs again when the list is new. */
  get agentsVersion() {
    watchStatus();
    return client.agentsVersion;
  },
  /** The same for the figures of the plans. */
  get plansVersion() {
    watchStatus();
    return client.plansVersion;
  },
  /** The same for the settings and the MCP servers. */
  get settingsVersion() {
    watchStatus();
    return client.settingsVersion;
  },
  /** The same for the summaries that are being written. */
  get summariesVersion() {
    watchStatus();
    return client.summariesVersion;
  },
  get version() {
    watchStatus();
    return client.version;
  },
  offers(feature: Feature): boolean {
    watchStatus();
    return client.offers(feature);
  },
  get rows(): RowStore {
    watchRows();
    return store;
  },
  actions: new HelperActions(client),
  start: () => client.start(),
  stop: () => client.stop(),
  openChat: (chatID: string) => client.openChat(chatID),
  openChanges: (chatID: string) => client.openPart("changes", chatID),
  openArtefacts: (chatID: string) => client.openPart("artefacts", chatID),
  openSubagents: (chatID: string) => client.openPart("subagents", chatID),
  openGallery: () => client.openGallery(),
  loadOlder: (chatID: string) => client.loadOlder(chatID),
};
