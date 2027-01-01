import type { ChatRows } from "$lib/data/rowStore";
import type { TurnRow } from "$lib/messages/rows";

/**
 * The turns held of a chat, oldest first. `turns` in its rows has those of every chat. They go by their places and not by their times,
 * because a clock can be put back.
 */
function ownTurns({ segments, turns }: ChatRows): TurnRow[] {
  const places = new Map(segments.map((segment, index) => [segment.id, index]));
  const placeOf = (turn: TurnRow) => places.get(turn.segment_id) ?? 0;
  const own = [...turns.values()].filter(turn => places.has(turn.segment_id));
  return own.sort((first, second) => placeOf(first) - placeOf(second) || first.position - second.position);
}

export function newestTurn(rows: ChatRows): TurnRow | undefined {
  return ownTurns(rows).at(-1);
}

export function findRunningTurn(rows: ChatRows): TurnRow | undefined {
  return ownTurns(rows).findLast(turn => turn.status === "running");
}
