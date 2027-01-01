import type { MethodName } from "$lib/messages/methods";

/** The parts of the interface that a helper may not have yet, each with a method that it can't do without. */
export const featureMethods = {
  aheadStart: "chat.prepare",
  alerts: "screen.set",
  archive: "chat.archive",
  background: "background.get",
  chatServers: "chat.servers",
  handover: "chat.previewHandover",
  summaries: "summary.write",
  outside: "outside.refresh",
  rename: "chat.rename",
  search: "search.find",
  serverImages: "servers.setImage",
  settings: "settings.get",
  sharedServers: "servers.share",
  setUp: "setup.get",
  subagents: "chat.subagents",
} as const satisfies Record<string, MethodName>;

export type Feature = keyof typeof featureMethods;
