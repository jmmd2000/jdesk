import type { ChatRow, ChildChat, OutsideSessionRow } from "./rows";

/** A chat for a test, with nothing going on in it. */
export function chatRow(columns: Partial<ChatRow> = {}): ChatRow {
  return {
    ...{ id: "chat-1", change: 1, project_id: null, folder: "/srv/garden", title: "Watering plan", title_by_user: null },
    ...{ origin: "jdesk", archived_at: null, last_error: null, last_activity_at: 0, activity_change: 1, seen_change: 0, model: null, effort: null, mode: null },
    ...{
      state: "idle",
      agent: "codex",
      agents: ["codex"],
      source: "live",
      is_shared: false,
      queue: [],
      queue_held: false,
      queue_held_reason: null,
      activity: null,
      turn_started_at: null,
      child: null,
      generation: 0,
    },
    ...columns,
  };
}

/** A session that was not opened yet. */
export function outsideSession(columns: Partial<OutsideSessionRow> = {}): OutsideSessionRow {
  return {
    ...{ id: "session-1", change: 1, agent: "antigravity", project_id: null, folder: "/srv/garden", title: "Net repairs" },
    ...{ updated_at: 0, updated_after_load: null, chat_id: null, hidden: false },
    ...columns,
  };
}

/** A chat that a turn of another chat started. */
export function childChat(id: string, origin: Partial<ChildChat["child"]> = {}): ChildChat {
  return { ...chatRow({ id }), child: { parent_chat_id: "chat", parent_turn_id: "turn", prompt: "How far?", status: "ended", started_at: 0, ended_at: 1, ...origin } };
}
