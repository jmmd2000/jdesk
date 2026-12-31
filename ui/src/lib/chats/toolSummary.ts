import type { ToolCallRow } from "$lib/messages/rows";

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

/** What a turn's tool calls did, one phrase for each kind, such as "Read 3 files" and "ran 1 command". */
export function summariseToolCalls(toolCalls: ToolCallRow[], subagentCount: number): string[] {
  const phrases = kinds.flatMap(({ kind, describe }) => {
    const calls = toolCalls.filter(toolCall => toolCall.kind === kind);
    return calls.length === 0 ? [] : [describe(calls)];
  });
  const others = toolCalls.filter(toolCall => !kinds.some(({ kind }) => kind === toolCall.kind));
  if (others.length > 0) phrases.push(`used ${count(others.length, "other tool")}`);
  if (subagentCount > 0) phrases.push(`used ${count(subagentCount, "subagent")}`);
  return phrases.map((phrase, index) => (index === 0 ? phrase[0].toUpperCase() + phrase.slice(1) : phrase));
}
