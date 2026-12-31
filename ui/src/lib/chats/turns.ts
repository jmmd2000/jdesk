import type { ChatRows } from "$lib/data/rowStore";
import type { TurnRow } from "$lib/messages/rows";

/** The turns held of a chat. `turns` in its rows has those of every chat. */
export function ownTurns({ segments, turns }: ChatRows): TurnRow[] {
  const segmentIDs = new Set(segments.map(segment => segment.id));
  return [...turns.values()].filter(turn => segmentIDs.has(turn.segment_id));
}

export function newestTurn(turns: TurnRow[]): TurnRow | undefined {
  return turns.toSorted((first, second) => second.started_at - first.started_at)[0];
}

export function findRunningTurn(rows: ChatRows): TurnRow | undefined {
  return newestTurn(ownTurns(rows).filter(turn => turn.status === "running"));
}
