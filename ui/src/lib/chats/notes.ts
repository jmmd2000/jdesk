import type { ChatRows } from "$lib/data/rowStore";
import type { ChatRow, TurnRow } from "$lib/messages/rows";

/** What a note's reply is asked to hold, in this order. */
const sectionTitles = ["Done", "Decided", "Left"] as const;

export interface NoteSection {
  title: (typeof sectionTitles)[number];
  text: string;
}

const codeFence = /^\s{0,3}(```|~~~)/;
/** A heading such as `## Done`, `**Done**` or `Done:`, alone on its line. */
const headingLine = /^\s{0,3}(?:#{1,6}\s+)?(\*\*|__)?([a-z]+):?\1:?\s*#*\s*$/i;

function findTitle(line: string): NoteSection["title"] | undefined {
  const isMarked = /^\s{0,3}#|\*\*|__|:/.test(line);
  const word = headingLine.exec(line)?.[2].toLowerCase();
  return isMarked ? sectionTitles.find(title => title.toLowerCase() === word) : undefined;
}

/**
 * Reads a note into its sections. Returns null when the note has to be shown whole: a heading is missing or comes twice, or there is text
 * before the first one, which no section would show.
 */
export function readNote(raw: string): NoteSection[] | null {
  const sections: { title: NoteSection["title"]; lines: string[] }[] = [];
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

/** A chat from outside jdesk has no agent running here that can write one, until it is carried on. */
export function canWriteNote({ agent, source, archived_at }: ChatRow): boolean {
  return agent !== null && source === "live" && archived_at === null;
}

/** The turn in which the chat's agent is writing a note, if there is one. */
export function findNoteTurn({ segments, turns }: Pick<ChatRows, "segments" | "turns">): TurnRow | undefined {
  const segmentIDs = new Set(segments.map(segment => segment.id));
  return [...turns.values()].find(turn => turn.kind === "note" && turn.status === "running" && segmentIDs.has(turn.segment_id));
}
