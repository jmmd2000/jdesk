import type { ChatServer } from "$lib/messages/replies";

/** More bars than this are too thin to point at. */
const mostBars = 40;

/** The calls of one turn, or of a few neighbouring ones. Turns are counted from 1. */
export interface TurnBar {
  first: number;
  last: number;
  calls: number;
}

/** A bar for each turn of the chat. In a long chat each one stands for the same number of turns, and the last one for what is left. */
export function turnBars(turnCount: number, callingTurns: ChatServer["turns"]): TurnBar[] {
  const turnsPerBar = Math.max(1, Math.ceil(turnCount / mostBars));
  const bars: TurnBar[] = [];
  for (let first = 1; first <= turnCount; first += turnsPerBar) {
    bars.push({ first, last: Math.min(first + turnsPerBar - 1, turnCount), calls: 0 });
  }
  for (const { turn, calls } of callingTurns) {
    const bar = bars[Math.floor((turn - 1) / turnsPerBar)];
    if (bar) bar.calls += calls;
  }
  return bars;
}

export function describeBar({ first, last, calls }: TurnBar): string {
  const turns = first === last ? `Turn ${first}` : `Turns ${first} to ${last}`;
  return `${turns}: ${describeCalls(calls)}`;
}

export function describeCalls(calls: number): string {
  return `${calls} ${calls === 1 ? "call" : "calls"}`;
}
