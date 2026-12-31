import type { McpServer, ServerValue } from "$lib/messages/replies";
import { joinCommand, splitCommand } from "./commandLine";

/** A header or a variable while it is edited. */
export interface DraftValue {
  name: string;
  text: string;
  isSecret: boolean;
  /** The helper has a secret for it, whose text it doesn't send. An empty text then means that one. */
  isStored: boolean;
}

/** A server while it is edited. It holds the fields of both kinds, so a look at the other kind loses nothing. */
export interface ServerDraft {
  id: string;
  name: string;
  isOn: boolean;
  kind: McpServer["connection"]["kind"];
  address: string;
  headers: DraftValue[];
  command: string;
  variables: DraftValue[];
}

export function emptyValue(): DraftValue {
  return { name: "", text: "", isSecret: true, isStored: false };
}

export function newDraft(id: string): ServerDraft {
  return { id, name: "", isOn: true, kind: "http", address: "", headers: [], command: "", variables: [] };
}

function draftValues(values: ServerValue[]): DraftValue[] {
  return values.map(({ name, value, is_secret: isSecret }) => ({ name, text: value ?? "", isSecret, isStored: value === null }));
}

export function toDraft({ id, name, is_on: isOn, connection }: McpServer): ServerDraft {
  const draft = { ...newDraft(id), name, isOn, kind: connection.kind };
  if (connection.kind === "http") return { ...draft, address: connection.address, headers: draftValues(connection.headers) };
  return { ...draft, command: joinCommand([connection.command, ...connection.arguments]), variables: draftValues(connection.variables) };
}

/** Leaves out a row with nothing in it. A null value keeps the text that the helper has. */
function sentValues(values: DraftValue[]): ServerValue[] {
  return values
    .filter(({ name, text, isStored }) => name.trim() !== "" || text !== "" || isStored)
    .map(({ name, text, isSecret, isStored }) => ({ name, value: text === "" && isStored ? null : text, is_secret: isSecret }));
}

/** What is saved. Returns null when a quote in the command is not closed. */
export function toServer(draft: ServerDraft): McpServer | null {
  const { id, name, isOn } = draft;
  const server = { id, name, is_on: isOn };
  if (draft.kind === "http") return { ...server, connection: { kind: "http", address: draft.address, headers: sentValues(draft.headers) } };
  const parts = splitCommand(draft.command);
  if (!parts) return null;
  const [command = "", ...rest] = parts;
  return { ...server, connection: { kind: "command", command, arguments: rest, variables: sentValues(draft.variables) } };
}

/** Whether the server has a secret for Antigravity to keep. */
export function hasSecret({ connection }: McpServer): boolean {
  return (connection.kind === "http" ? connection.headers : connection.variables).some(value => value.is_secret);
}

export function describeConnection({ connection }: McpServer): string {
  return connection.kind === "http" ? connection.address : joinCommand([connection.command, ...connection.arguments]);
}
