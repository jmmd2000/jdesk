/** Splits a command into its program and arguments. A part in single or double quotes stays whole. Returns null when a quote is not closed. */
export function splitCommand(line: string): string[] | null {
  const parts: string[] = [];
  let part: string | null = null;
  let quote: string | null = null;
  for (const character of line) {
    if (quote !== null) {
      if (character === quote) quote = null;
      else part = (part ?? "") + character;
    } else if (character === "'" || character === '"') {
      quote = character;
      part ??= "";
    } else if (/\s/.test(character)) {
      if (part !== null) parts.push(part);
      part = null;
    } else {
      part = (part ?? "") + character;
    }
  }
  if (quote !== null) return null;
  return part === null ? parts : [...parts, part];
}

function quotePart(part: string): string {
  if (part !== "" && !/[\s'"]/.test(part)) return part;
  // A part with both kinds of quote is written in pieces that touch.
  return part === "" ? "''" : (part.match(/[^']+|'+/g) ?? []).map(piece => (piece.startsWith("'") ? `"${piece}"` : `'${piece}'`)).join("");
}

/** The line that `splitCommand` splits into these parts. */
export function joinCommand(parts: string[]): string {
  return parts.map(quotePart).join(" ");
}
