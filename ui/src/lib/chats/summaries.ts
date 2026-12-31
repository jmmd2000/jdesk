import type { ChatRows } from "$lib/data/rowStore";
import type { TurnRow } from "$lib/messages/rows";

/** What a summary's reply is asked to hold, in this order. */
const sectionTitles = ["Done", "Decided", "Left"] as const;

export interface SummarySection {
  title: (typeof sectionTitles)[number];
  text: string;
}

const codeFence = /^\s{0,3}(```|~~~)/;
/** A heading such as `## Done`, `**Done**` or `Done:`, alone on its line. */
const headingLine = /^\s{0,3}(?:#{1,6}\s+)?(\*\*|__)?([a-z]+):?\1:?\s*#*\s*$/i;

function findTitle(line: string): SummarySection["title"] | undefined {
  const isMarked = /^\s{0,3}#|\*\*|__|:/.test(line);
  const word = headingLine.exec(line)?.[2].toLowerCase();
  return isMarked ? sectionTitles.find(title => title.toLowerCase() === word) : undefined;
}

/**
 * Reads a summary into its sections. Returns null when the summary has to be shown whole: a heading is missing or comes twice, or there is text
 * before the first one, which no section would show.
 */
export function readSummary(raw: string): SummarySection[] | null {
  const sections: { title: SummarySection["title"]; lines: string[] }[] = [];
  let isInCode = false;
  for (const line of raw.split(/\r?\n/)) {
    if (codeFence.test(line)) isInCode = !isInCode;
    const title = isInCode ? undefined : findTitle(line);
    if (title) sections.push({ title, lines: [] });
    else if (sections.length > 0) sections.at(-1)?.lines.push(line);
    else if (line.trim() !== "") return null;
  }
  const hasEachOnce = sections.length === sectionTitles.length && sectionTitles.every(title => sections.some(section => section.title === title));
  if (!hasEachOnce) return null;
  return sections.map(({ title, lines }) => ({ title, text: lines.join("\n").trim() }));
}

/** The turn in which the chat's agent is writing a summary, if there is one. */
export function findSummaryTurn({ segments, turns }: Pick<ChatRows, "segments" | "turns">): TurnRow | undefined {
  const segmentIDs = new Set(segments.map(segment => segment.id));
  return [...turns.values()].find(turn => turn.kind === "summary" && turn.status === "running" && segmentIDs.has(turn.segment_id));
}
