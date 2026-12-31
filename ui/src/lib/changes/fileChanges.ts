import { showUnseen } from "$lib/chats/approvals";
import { shortenPath } from "$lib/chats/labels";
import type { ChatRows } from "$lib/data/rowStore";
import type { Agent, ToolCallRow } from "$lib/messages/rows";

/** One change to one file, by one tool call. */
export interface FileEdit {
  /** A call can change a file in more than one place. */
  key: string;
  toolCall: ToolCallRow;
  agent: Agent | null;
  added: number;
  removed: number;
  diffHash: string;
}

export interface ChangedFile {
  path: string;
  added: number;
  removed: number;
  /** Oldest first. */
  edits: FileEdit[];
}

/** The files that a chat's tool calls changed, in the order they were first changed. */
export function groupByFile(toolCalls: ToolCallRow[], { turns, segments }: Pick<ChatRows, "turns" | "segments">): ChangedFile[] {
  const files = new Map<string, ChangedFile>();
  for (const toolCall of toolCalls) {
    const segment = segments.find(candidate => candidate.id === turns.get(toolCall.turn_id)?.segment_id);
    if (segment?.hidden) continue;
    toolCall.diffs.forEach(({ path, added, removed, diff_hash: diffHash }, index) => {
      const file = files.get(path) ?? { path, added: 0, removed: 0, edits: [] };
      const edit = { key: `${toolCall.id} ${index}`, toolCall, agent: segment?.agent ?? null, added, removed, diffHash };
      files.set(path, { path, added: file.added + added, removed: file.removed + removed, edits: [...file.edits, edit] });
    });
  }
  return [...files.values()];
}

/** The path from the chat's folder, or from the home folder for a file outside it. */
export function pathInFolder(path: string, folder: string): string {
  return path.startsWith(`${folder}/`) ? path.slice(folder.length + 1) : shortenPath(path);
}

/** What a call says it did, with the subagent that made it. */
export function callName({ toolCall }: FileEdit): string {
  const name = showUnseen(toolCall.title);
  return toolCall.subagent_title ? `${name} · ${showUnseen(toolCall.subagent_title)}` : name;
}
