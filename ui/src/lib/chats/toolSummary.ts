import type { ToolCallRow } from "$lib/messages/rows";
import type { ArtefactWrite, ArtefactWrites } from "./artefactWrites";

function count(number: number, noun: string): string {
  return `${number} ${noun}${number === 1 ? "" : "s"}`;
}

/** How many files the calls touched. A call that names no file counts as one. */
function countFiles(toolCalls: ToolCallRow[]): number {
  const files = new Set(toolCalls.flatMap(toolCall => toolCall.locations));
  const unnamed = toolCalls.filter(toolCall => toolCall.locations.length === 0);
  return files.size + unnamed.length;
}

const kinds: { kind: string; describe: (toolCalls: ToolCallRow[]) => string }[] = [
  { kind: "read", describe: calls => `read ${count(countFiles(calls), "file")}` },
  { kind: "search", describe: calls => `searched ${count(calls.length, "time")}` },
  { kind: "fetch", describe: calls => `fetched ${count(calls.length, "page")}` },
  { kind: "execute", describe: calls => `ran ${count(calls.length, "command")}` },
  { kind: "edit", describe: calls => `edited ${count(countFiles(calls), "file")}` },
  { kind: "delete", describe: calls => `deleted ${count(countFiles(calls), "file")}` },
  { kind: "move", describe: calls => `moved ${count(countFiles(calls), "file")}` },
];

function countArtefacts(artefactIDs: Set<string>): string {
  return artefactIDs.size === 1 ? "an artefact" : `${artefactIDs.size} artefacts`;
}

/** One that was made here and then changed counts as made. */
function describeArtefacts(writes: ArtefactWrite[]): string[] {
  const made = new Set(writes.filter(write => write.isNew).map(write => write.artefactID));
  const changed = new Set(writes.map(write => write.artefactID)).difference(made);
  return [...(made.size > 0 ? [`made ${countArtefacts(made)}`] : []), ...(changed.size > 0 ? [`changed ${countArtefacts(changed)}`] : [])];
}

/** The call without the artefacts among its files, or nothing when it has no other file. */
function withoutArtefacts(toolCall: ToolCallRow, writes: ArtefactWrites): ToolCallRow[] {
  const artefacts = writes.get(toolCall.id);
  if (!artefacts) return [toolCall];
  const locations = toolCall.locations.filter(location => !artefacts.some(write => write.location === location));
  return locations.length > 0 ? [{ ...toolCall, locations }] : [];
}

/** What a turn's tool calls did, one phrase for each kind, such as "Read 3 files" and "ran 1 command". An artefact is not counted as a file. */
export function summariseToolCalls(allCalls: ToolCallRow[], writes: ArtefactWrites = new Map()): string[] {
  const toolCalls = allCalls.flatMap(toolCall => withoutArtefacts(toolCall, writes));
  const phrases = kinds.flatMap(({ kind, describe }) => {
    const calls = toolCalls.filter(toolCall => toolCall.kind === kind);
    return calls.length === 0 ? [] : [describe(calls)];
  });
  phrases.push(...describeArtefacts(allCalls.flatMap(toolCall => writes.get(toolCall.id) ?? [])));
  const others = toolCalls.filter(toolCall => !kinds.some(({ kind }) => kind === toolCall.kind));
  if (others.length > 0) phrases.push(`used ${count(others.length, "other tool")}`);
  return phrases.map((phrase, index) => (index === 0 ? phrase[0].toUpperCase() + phrase.slice(1) : phrase));
}
