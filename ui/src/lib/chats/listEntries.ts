import type { Agent, ChatRow, OutsideSessionRow } from "$lib/messages/rows";
import { chatTitle } from "./labels";

/** A line of the chat list: a chat, or a session from outside jdesk that is not a chat yet. */
export interface ListEntry {
  /** The chat's ID, or the session's when `chat` is null. */
  id: string;
  title: string;
  agent: Agent | null;
  projectID: string | null;
  folder: string;
  lastActivityAt: number;
  state: ChatRow["state"];
  /** `outside` for a chat that another program runs, and `unopened` for a session that jdesk has not read. */
  mark: "outside" | "unopened" | null;
  chat: ChatRow | null;
}

function chatEntry(chat: ChatRow): ListEntry {
  return {
    ...{ id: chat.id, title: chatTitle(chat), agent: chat.agent, projectID: chat.project_id, folder: chat.folder },
    ...{ lastActivityAt: chat.last_activity_at, state: chat.state, mark: chat.source === "live" ? null : "outside", chat },
  };
}

function sessionEntry(session: OutsideSessionRow): ListEntry {
  return {
    ...{ id: session.id, title: chatTitle({ title: session.title, title_by_user: null }), agent: session.agent, projectID: session.project_id, folder: session.folder },
    ...{ lastActivityAt: session.updated_at, state: "idle", mark: "unopened", chat: null },
  };
}

/** The chats to list, newest first: those not archived. A child is found in its parent. */
export function listedChats(chats: ChatRow[]): ChatRow[] {
  return chats.filter(chat => chat.archived_at === null && chat.child === null).sort((first, second) => second.last_activity_at - first.last_activity_at || first.id.localeCompare(second.id));
}

/** The chats and the unopened sessions, newest first. */
export function listEntries(chats: ChatRow[], unopenedSessions: OutsideSessionRow[]): ListEntry[] {
  const entries = [...listedChats(chats).map(chatEntry), ...unopenedSessions.map(sessionEntry)];
  return entries.sort((first, second) => second.lastActivityAt - first.lastActivityAt || first.id.localeCompare(second.id));
}

export function matchTitles(entries: ListEntry[], searchText: string): ListEntry[] {
  const wanted = searchText.trim().toLowerCase();
  return entries.filter(entry => entry.title.toLowerCase().includes(wanted));
}

/** The archived chats with when each was archived, the last one first. */
export function archivedChats(chats: ChatRow[]): { chat: ChatRow; archivedAt: number }[] {
  return chats.flatMap(chat => (chat.archived_at === null ? [] : { chat, archivedAt: chat.archived_at })).sort((first, second) => second.archivedAt - first.archivedAt);
}
