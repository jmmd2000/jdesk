import type { ChatRow, ProjectRow } from "$lib/messages/rows";
import { chatTitle } from "./labels";
import { isToday } from "./times";

export type Grouping = "project" | "state";

export interface ChatGroup {
  key: string;
  label: string;
  /** The chats in it are waiting for an answer. */
  needsAnswer: boolean;
  /** The number of chats is always shown, not only while the group is folded. */
  isCounted: boolean;
  chats: ChatRow[];
}

type FindProject = (projectID: string | null) => ProjectRow | undefined;

export function isWaitingForAnswer(chat: ChatRow): boolean {
  return chat.state === "approval" || chat.state === "question";
}

/** The chats to list, newest first: those not archived whose title holds the words looked for. A child is found in its parent. */
export function listedChats(chats: ChatRow[], searchText: string): ChatRow[] {
  const wanted = searchText.trim().toLowerCase();
  return chats
    .filter(chat => chat.archived_at === null && chat.child === null && chatTitle(chat).toLowerCase().includes(wanted))
    .sort((first, second) => second.last_activity_at - first.last_activity_at || first.id.localeCompare(second.id));
}

/** Projects in the order of their newest chat, then the chats with no project. */
function groupByProject(chats: ChatRow[], findProject: FindProject): ChatGroup[] {
  const groups = new Map<string, ChatGroup>();
  const unfiled: ChatGroup = { key: "unfiled", label: "Unfiled", needsAnswer: false, isCounted: false, chats: [] };
  for (const chat of chats) {
    const project = findProject(chat.project_id);
    if (!project) {
      unfiled.chats.push(chat);
      continue;
    }
    const group = groups.get(project.id) ?? { key: project.id, label: project.name, needsAnswer: false, isCounted: false, chats: [] };
    group.chats.push(chat);
    groups.set(project.id, group);
  }
  return [...groups.values(), unfiled];
}

function groupByState(chats: ChatRow[], now: number): ChatGroup[] {
  const settled = chats.filter(chat => chat.state === "idle");
  return [
    { key: "needs-you", label: "Needs you", needsAnswer: true, isCounted: true, chats: chats.filter(isWaitingForAnswer) },
    { key: "working", label: "Working", needsAnswer: false, isCounted: true, chats: chats.filter(chat => chat.state === "working" || chat.state === "stopping") },
    { key: "today", label: "Today", needsAnswer: false, isCounted: false, chats: settled.filter(chat => isToday(chat.last_activity_at, now)) },
    { key: "earlier", label: "Earlier", needsAnswer: false, isCounted: false, chats: settled.filter(chat => !isToday(chat.last_activity_at, now)) },
  ];
}

export function groupChats(chats: ChatRow[], grouping: Grouping, findProject: FindProject, now: number): ChatGroup[] {
  const groups = grouping === "project" ? groupByProject(chats, findProject) : groupByState(chats, now);
  return groups.filter(group => group.chats.length > 0);
}
