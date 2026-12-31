import type { ChatRow, ProjectRow } from "$lib/messages/rows";
import type { ListEntry } from "./listEntries";

export type Grouping = "project" | "state";

export interface ChatGroup {
  key: string;
  label: string;
  /** The chats in it are waiting for an answer. */
  needsAnswer: boolean;
  /** The number of chats is always shown, not only while the group is folded. */
  isCounted: boolean;
  entries: ListEntry[];
}

type FindProject = (projectID: string | null) => ProjectRow | undefined;

export function isWaitingForAnswer(chat: Pick<ChatRow, "state">): boolean {
  return chat.state === "approval" || chat.state === "question";
}

/** Projects in the order of their newest chat, then the chats with no project. */
function groupByProject(entries: ListEntry[], findProject: FindProject): ChatGroup[] {
  const groups = new Map<string, ChatGroup>();
  const unfiled: ChatGroup = { key: "unfiled", label: "Unfiled", needsAnswer: false, isCounted: false, entries: [] };
  for (const entry of entries) {
    const project = findProject(entry.projectID);
    if (!project) {
      unfiled.entries.push(entry);
      continue;
    }
    const group = groups.get(project.id) ?? { key: project.id, label: project.name, needsAnswer: false, isCounted: false, entries: [] };
    group.entries.push(entry);
    groups.set(project.id, group);
  }
  return [...groups.values(), unfiled];
}

/** A chat that needs the user comes first. Each state has its chats in the order of the list, the newest first. */
function groupByState(entries: ListEntry[]): ChatGroup[] {
  return [
    { key: "needs-you", label: "Needs you", needsAnswer: true, isCounted: true, entries: entries.filter(isWaitingForAnswer) },
    { key: "working", label: "Working", needsAnswer: false, isCounted: true, entries: entries.filter(entry => entry.state === "working" || entry.state === "stopping") },
    { key: "idle", label: "Idle", needsAnswer: false, isCounted: true, entries: entries.filter(entry => entry.state === "idle") },
  ];
}

export function groupChats(entries: ListEntry[], grouping: Grouping, findProject: FindProject): ChatGroup[] {
  const groups = grouping === "project" ? groupByProject(entries, findProject) : groupByState(entries);
  return groups.filter(group => group.entries.length > 0);
}
