import type { ToolCallRow } from "$lib/messages/rows";
import type { ArtefactWrites } from "./artefactWrites";

/** What a step did, which gives it its colour. */
export type Work = "read" | "edit" | "run" | "search" | "artefact" | "other";

export interface WorkBlock {
  work: Work;
  /** The width beside the other blocks. */
  weight: number;
  isRunning: boolean;
}

const works: Record<string, Work> = { read: "read", edit: "edit", delete: "edit", move: "edit", execute: "run", search: "search", fetch: "search" };
/** More blocks than this would be too thin to see. */
const mostBlocks = 24;
const widest = 10;

export function workOf(toolCall: Pick<ToolCallRow, "id" | "kind">, writes: ArtefactWrites): Work {
  if (writes.has(toolCall.id)) return "artefact";
  return works[toolCall.kind] ?? "other";
}

/** Grows slower than the time, so that one long command leaves room for the rest. */
function weigh(milliseconds: number): number {
  return Math.min(widest, 1 + Math.sqrt(Math.max(0, milliseconds) / 1000));
}

/** Puts neighbours that did the same in one block. */
function joinNeighbours(blocks: WorkBlock[]): WorkBlock[] {
  return blocks.reduce<WorkBlock[]>((joined, block) => {
    const last = joined.at(-1);
    if (last?.work !== block.work) return [...joined, block];
    return [...joined.slice(0, -1), { work: block.work, weight: Math.min(widest, last.weight + block.weight), isRunning: block.isRunning }];
  }, []);
}

/** One block for each tool call, wider for a slow one. Without times they are all as wide. */
export function workBlocks(toolCalls: ToolCallRow[], now: number | null, writes: ArtefactWrites = new Map()): WorkBlock[] {
  const blocks = toolCalls.map(call => ({
    work: workOf(call, writes),
    weight: now === null ? 2 : weigh((call.ended_at ?? now) - call.started_at),
    isRunning: now !== null && call.ended_at === null,
  }));
  return blocks.length > mostBlocks ? joinNeighbours(blocks) : blocks;
}

/** From the start of the first call to the end of the last one, or null when one still runs. */
export function workTime(toolCalls: ToolCallRow[]): number | null {
  const ends = toolCalls.map(call => call.ended_at);
  if (toolCalls.length === 0 || ends.includes(null)) return null;
  return Math.max(...ends.map(Number)) - Math.min(...toolCalls.map(call => call.started_at));
}
