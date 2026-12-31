/** The mark of an MCP server: squares in one colour, made from its name alone. */

/** How many squares the mark is wide and high. */
const size = 7;
/** The column that the mark is mirrored around. */
const middle = 3;
/** Far enough apart to tell one server from another. */
const hues = [42, 75, 155, 195, 245, 275, 310, 350];

export interface MarkSquare {
  x: number;
  y: number;
  isFaint: boolean;
}

/** A number from 0 to 4294967295 for a text, always the same one. This is the FNV-1a hash. */
function hashOf(text: string): number {
  let hash = 2166136261;
  for (const character of text) hash = Math.imul(hash ^ (character.codePointAt(0) ?? 0), 16777619);
  return hash >>> 0;
}

/** Gives numbers between 0 and 1 that look random and are the same each time for one text. */
function numbersFrom(text: string): () => number {
  const largest = 2147483647;
  // It would stay at 0 for ever.
  let current = hashOf(text) % largest || 1;
  return () => {
    current = (current * 48271) % largest;
    return current / largest;
  };
}

/** The squares that are filled. The right half mirrors the left one. */
export function markSquares(name: string): MarkSquare[] {
  const next = numbersFrom(`${name}j`);
  const squares: MarkSquare[] = [];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x <= middle; x++) {
      // The middle is nearly always filled, and a corner seldom.
      const distance = Math.hypot(x - middle, y - middle) / 4.4;
      if (next() <= distance * 0.95) continue;
      const isFaint = next() < 0.3;
      squares.push({ x, y, isFaint });
      if (x < middle) squares.push({ x: size - 1 - x, y, isFaint });
    }
  }
  return squares;
}

export function serverColour(name: string): string {
  const hue = hues[hashOf(`${name}c`) % hues.length];
  return `light-dark(oklch(0.6 0.15 ${hue}), oklch(0.76 0.13 ${hue}))`;
}
