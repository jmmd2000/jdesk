/** The place of a message that is still to come, in dots. */
export interface Shape {
  x: number;
  y: number;
  width: number;
  height: number;
  /** A message of the user's, which is a bubble on the right. The others are lines of text. */
  isBubble: boolean;
}

const lineGap = 8;
const lineHeight = 3;
const cornerRadius = 4.5;

/** Repeatable values from 0 to 1. */
function valuesFrom(text: string): () => number {
  let seed = 7;
  for (const character of text) seed = (seed * 31 + character.charCodeAt(0)) >>> 0;
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

/** Made-up messages that fill the area from its foot up. A chat has the same ones every time. */
export function messageShapes(chatID: string, area: { width: number; height: number; left: number; columnWidth: number }): Shape[] {
  const next = valuesFrom(chatID);
  const { left, columnWidth } = area;
  const shapes: Shape[] = [];
  let y = area.height - 20;
  while (y > -20) {
    const lines = 2 + Math.floor(next() * 3);
    for (let line = 0; line < lines; line++) {
      const part = line === 0 ? 0.3 + next() * 0.35 : 0.84 + next() * 0.14;
      shapes.push({ x: left, y: y - line * lineGap, width: Math.round(columnWidth * part), height: lineHeight, isBubble: false });
    }
    y -= lines * lineGap + 4;
    if (next() > 0.35) {
      shapes.push({ x: left, y, width: Math.round(30 + next() * 23), height: lineHeight, isBubble: false });
      y -= 11;
    }
    const width = Math.round(columnWidth * (0.3 + next() * 0.4));
    const height = next() > 0.6 ? 23 : 15;
    shapes.push({ x: left + columnWidth - width, y: y - height + 3, width, height, isBubble: true });
    y -= height + 15;
  }
  return shapes;
}

/** Calls `visit` for each dot of a shape. The corners of a bubble are round. */
export function eachDot(shape: Shape, visit: (x: number, y: number) => void): void {
  for (let y = 0; y < shape.height; y++) {
    for (let x = 0; x < shape.width; x++) {
      if (!shape.isBubble || !isCutCorner(shape, x, y)) visit(x, y);
    }
  }
}

function isCutCorner({ width, height }: Shape, x: number, y: number): boolean {
  const across = cornerRadius - Math.min(x, width - 1 - x);
  const down = cornerRadius - Math.min(y, height - 1 - y);
  return across > 0 && down > 0 && Math.hypot(across, down) > cornerRadius + 0.2;
}
