/** How many lines of a long message show before it is opened. */
export const shownLines = 12;
/** A message with only these many more is shown whole, because a button for them would take as much room. */
const spareLines = 3;

export function isTooLong(lines: number): boolean {
  return lines > shownLines + spareLines;
}
