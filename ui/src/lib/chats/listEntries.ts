import type { Agent, ChatRow, OutsideSessionRow } from "$lib/messages/rows";
import { chatTitle } from "./labels";

/** A line of the chat list: a chat, or a session from outside jdesk that is not a chat yet. */
export interface ListEntry {
  /** The chat's ID, or the session's when `chat` is null. */
  id: string;
  title: string;
  /** Those that the chat used, the current one first. */
  agents: Agent[];
  projectID: string | null;
  folder: string;
  lastActivityAt: number;
  state: ChatRow["state"];
  /** `outside` for a chat that another program runs, and `unopened` for a session that is not a chat yet. */
  mark: "outside" | "unopened" | null;
  /** Its last turn has ended, and the user has not seen that. */
  isUnread: boolean;
  chat: ChatRow | null;
}

/** What came in from another program was seen there, so it doesn't count. */
function isUnread(chat: ChatRow): boolean {
  return chat.state === "idle" && chat.source === "live" && chat.activity_change > chat.seen_change;
}

function chatEntry(chat: ChatRow): ListEntry {
  return {
    ...{ id: chat.id, title: chatTitle(chat), agents: chat.agents, projectID: chat.project_id, folder: chat.folder },
    ...{ lastActivityAt: chat.last_activity_at, state: chat.state, mark: chat.source === "live" ? null : "outside", isUnread: isUnread(chat), chat },
  };
}

function sessionEntry(session: OutsideSessionRow): ListEntry {
  return {
    ...{ id: session.id, title: chatTitle({ title: session.title, title_by_user: null }), agents: [session.agent], projectID: session.project_id, folder: session.folder },
    ...{ lastActivityAt: session.updated_at, state: "idle", mark: "unopened", isUnread: false, chat: null },
  };
}

/** The chats to list, the latest activity first: those not archived. A child is found in its parent. */
export function listedChats(chats: ChatRow[]): ChatRow[] {
  return chats
    .filter(chat => chat.archived_at === null && chat.child === null)
    .toSorted((first, second) => second.activity_change - first.activity_change || second.last_activity_at - first.last_activity_at);
}

/** The chats in their order, with each unopened session in front of the first chat that is older. A session has nothing but its time to go by. */
export function listEntries(chats: ChatRow[], unopenedSessions: OutsideSessionRow[]): ListEntry[] {
  const entries: ListEntry[] = [];
  const sessions = unopenedSessions.map(sessionEntry).toSorted((first, second) => second.lastActivityAt - first.lastActivityAt || first.id.localeCompare(second.id));
  for (const chat of listedChats(chats).map(chatEntry)) {
    while (sessions[0] && sessions[0].lastActivityAt > chat.lastActivityAt) entries.push(...sessions.splice(0, 1));
    entries.push(chat);
  }
  return [...entries, ...sessions];
}

export function matchTitles(entries: ListEntry[], searchText: string): ListEntry[] {
  const wanted = searchText.trim().toLowerCase();
  return entries.filter(entry => entry.title.toLowerCase().includes(wanted));
}

/** The archived chats with when each was archived, the last one first. */
export function archivedChats(chats: ChatRow[]): { chat: ChatRow; archivedAt: number }[] {
  return chats.flatMap(chat => (chat.archived_at === null ? [] : { chat, archivedAt: chat.archived_at })).sort((first, second) => second.archivedAt - first.archivedAt);
}
