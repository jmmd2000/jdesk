import { createSubscriber } from "svelte/reactivity";
import type { Feature } from "$lib/data/features";
import { HelperActions } from "$lib/data/helperActions";
import { HelperClient } from "$lib/data/helperClient";
import { RowStore } from "$lib/data/rowStore";
import { isSignedOut, readPageSecret } from "$lib/data/signIn";

const store = new RowStore();
const client = new HelperClient({
  store,
  createSocket: () => new WebSocket(new URL("/api", location.href)),
  readSecret: readPageSecret,
  isSignedOut,
  report: (problem, detail) => console.error(problem, detail),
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
