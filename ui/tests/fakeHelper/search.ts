import type { SearchFindParams } from "../../src/lib/generated/api.ts";
import type { FoundText, SearchHit } from "../../src/lib/messages/replies.ts";
import type { MessageRow } from "../../src/lib/messages/rows.ts";
import type { FakeRecord } from "./record.ts";

// A plain search for text in the made-up chats.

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

/** The chats with a message that holds the text, each with its newest one. What the agent thought and the text of a handover are left out. */
export function findText(record: FakeRecord, { text, project_id: projectID, agent, since }: SearchFindParams, limit: number): FoundText {
  const needle = text.trim().toLowerCase();
  const turns = new Map(record.list("turn").map(turn => [turn.id, turn]));
  const segments = new Map(record.list("segment").map(segment => [segment.id, segment]));
  const isFound = (message: MessageRow) => (message.role === "user" || message.role === "agent") && message.text.toLowerCase().includes(needle);

  const toHit = (message: MessageRow): SearchHit[] => {
    const turn = turns.get(message.turn_id);
    const segment = segments.get(turn?.segment_id ?? "");
    if (!turn || !segment || segment.hidden || (agent && segment.agent !== agent) || (since && turn.started_at < since)) return [];
    const { id, position, role, subagent_id } = message;
    const start = message.text.toLowerCase().indexOf(needle);
    return [{ ...{ message_id: id, position, role, agent: segment.agent, subagent_id }, at: turn.started_at, snippet: snippet(message.text, start, needle.length) }];
  };
  const found = Map.groupBy(record.list("message").filter(isFound), message => message.chat_id);
  const results = record
    .list("chat")
    .filter(chat => !projectID || chat.project_id === projectID)
    .flatMap(chat => {
      const messages = found.get(chat.id) ?? [];
      const hits = messages.flatMap(toHit).sort((first, second) => second.position - first.position);
      return hits.length > 0 ? [{ chat_id: chat.id, count: needle === "" ? 1 : hits.length, hit: hits[0] }] : [];
    })
    .sort((first, second) => second.hit.at - first.hit.at);
  return { results: results.slice(0, limit), total: results.length };
}
