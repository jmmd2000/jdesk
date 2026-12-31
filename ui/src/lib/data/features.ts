import type { PlannedParams } from "$lib/messages/methods";

/** The parts of the interface that a helper may not have yet, each with a method that it can't do without. */
export const featureMethods = {
  archive: "chat.archive",
  handover: "chat.previewHandover",
  notes: "note.write",
  outside: "outside.refresh",
  search: "search.find",
  setUp: "setup.get",
  subagents: "chat.subagents",
} as const satisfies Record<string, keyof PlannedParams>;

export type Feature = keyof typeof featureMethods;
