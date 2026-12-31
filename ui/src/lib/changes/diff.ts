export interface DiffLine {
  /** `gap` stands for the lines left out between two parts of a file. */
  type: "added" | "removed" | "same" | "gap";
  /** The line's number in the file, after the change. A removed line has the number it had before. A gap has none. */
  number: number | null;
  text: string;
}

const partHeader = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;

/**
 * Reads the lines of a unified diff. A part's header says how many lines follow, so a changed line that itself looks like a header,
 * such as a removed `-- note`, is read as a line. Text outside the parts, such as the file names, is left out.
 */
export function parseDiff(diff: string): DiffLine[] {
  const lines: DiffLine[] = [];
  let before = { next: 0, left: 0 };
  let after = { next: 0, left: 0 };
  for (const line of diff.split("\n").map(text => text.replace(/\r$/, ""))) {
    if (before.left <= 0 && after.left <= 0) {
      const header = partHeader.exec(line);
      if (!header) continue;
      before = { next: Number(header[1]), left: Number(header[2] ?? 1) };
      after = { next: Number(header[3]), left: Number(header[4] ?? 1) };
      if (lines.length > 0) lines.push({ type: "gap", number: null, text: "" });
      continue;
    }
    const text = line.slice(1);
    if (line.startsWith("+")) {
      lines.push({ type: "added", number: after.next, text });
      after = { next: after.next + 1, left: after.left - 1 };
    } else if (line.startsWith("-")) {
      lines.push({ type: "removed", number: before.next, text });
      before = { next: before.next + 1, left: before.left - 1 };
    } else if (!line.startsWith("\\")) {
      // Some tools leave out the space in front of an empty line.
      lines.push({ type: "same", number: after.next, text });
      before = { next: before.next + 1, left: before.left - 1 };
      after = { next: after.next + 1, left: after.left - 1 };
    }
  }
  return lines;
}
