import type { SearchFilters } from "../../src/lib/search/filters.ts";
import type { FoundText, SearchHit } from "../../src/lib/messages/replies.ts";
import type { MessageRow } from "../../src/lib/messages/rows.ts";
import type { FakeRecord } from "./record.ts";

// A plain search for text in the made-up chats.

const hitsPerChat = 3;
const lettersAround = 48;

function snippet(text: string, start: number, length: number): SearchHit["snippet"] {
  const from = Math.max(0, start - lettersAround);
  const end = start + length;
  const pieces = [
    { text: `${from > 0 ? "…" : ""}${text.slice(from, start)}`, is_match: false },
    { text: text.slice(start, end), is_match: true },
    { text: `${text.slice(end, end + lettersAround)}${text.length > end + lettersAround ? "…" : ""}`, is_match: false },
  ];
  return pieces.filter(piece => piece.text !== "");
}

/** Every message that holds the text, by chat. What the agent thought and the text of a handover are left out. */
export function findText(record: FakeRecord, wanted: string, limit: number, { projectID, agent }: SearchFilters): FoundText {
  const needle = wanted.toLowerCase();
  const turns = new Map(record.list("turn").map(turn => [turn.id, turn]));
  const agents = new Map(record.list("segment").map(segment => [segment.id, segment]));
  const isFound = (message: MessageRow) => (message.role === "user" || message.role === "agent") && message.text.toLowerCase().includes(needle);
  const found = record
    .list("message")
    .filter(isFound)
    .sort((first, second) => second.position - first.position);

  const toHit = (message: MessageRow): SearchHit[] => {
    const turn = turns.get(message.turn_id);
    const segment = agents.get(turn?.segment_id ?? "");
    if (!turn || !segment || segment.hidden || (agent && segment.agent !== agent)) return [];
    const start = message.text.toLowerCase().indexOf(needle);
    return [
      {
        message_id: message.id,
        position: message.position,
        role: message.role,
        agent: segment.agent,
        subagent_id: message.subagent_id,
        at: turn.started_at,
        snippet: snippet(message.text, start, needle.length),
      },
    ];
  };
  const results = record
    .list("chat")
    .filter(chat => !projectID || chat.project_id === projectID)
    .sort((first, second) => second.last_activity_at - first.last_activity_at)
    .flatMap(chat => {
      const hits = found.filter(message => message.chat_id === chat.id).flatMap(toHit);
      return hits.length > 0 ? [{ chat_id: chat.id, count: hits.length, hits: hits.slice(0, hitsPerChat) }] : [];
    });
  return { results: results.slice(0, limit), more: results.length > limit };
}
