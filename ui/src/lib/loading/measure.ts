import { dotSize, type Colour } from "./picture";
import type { MarkDot, Place } from "./scene";
import type { Agent } from "$lib/messages/rows";
import { agentLogos } from "$lib/components/agentLogos";

/** The width of an agent's logo, in dots. */
const markSize = 54;
/** A line of text is lower than this. What is higher is an image or a box. */
const highestLine = 40;

/** Reads a colour of the theme as red, green and blue. */
export function readColour(element: HTMLElement, name: string): Colour {
  const canvas = new OffscreenCanvas(1, 1);
  const context = canvas.getContext("2d");
  if (!context) return [128, 128, 128];
  element.style.color = `var(${name})`;
  context.fillStyle = getComputedStyle(element).color;
  element.style.removeProperty("color");
  context.fillRect(0, 0, 1, 1);
  const [red, green, blue] = context.getImageData(0, 0, 1, 1).data;
  return [red, green, blue];
}

/** Turns an agent's logo into dots. `plain` is the colour of a logo that has none. */
export async function readMark(agent: Agent, plain: Colour): Promise<MarkDot[]> {
  const { file, isPlain } = agentLogos[agent];
  const image = new Image();
  image.src = file;
  await image.decode();
  const canvas = new OffscreenCanvas(markSize, markSize);
  const context = canvas.getContext("2d");
  if (!context) return [];
  context.drawImage(image, 0, 0, markSize, markSize);
  const { data } = context.getImageData(0, 0, markSize, markSize);
  const dots: MarkDot[] = [];
  for (let index = 0; index < markSize * markSize; index++) {
    const [red, green, blue, cover] = data.subarray(index * 4, index * 4 + 4);
    if (cover <= 110) continue;
    dots.push({ x: (index % markSize) - markSize / 2, y: Math.floor(index / markSize) - markSize / 2, colour: isPlain ? plain : [red, green, blue] });
  }
  return dots;
}

/** Finds the words of the content that are in view. */
export function readWords(stage: HTMLElement, content: HTMLElement): Place[] {
  const view = stage.getBoundingClientRect();
  const words: Place[] = [];
  const range = document.createRange();
  const texts = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    range.selectNodeContents(texts.currentNode);
    for (const box of range.getClientRects()) {
      if (box.bottom < view.top || box.top > view.bottom || box.width < 8 || box.height > highestLine) continue;
      words.push(...placesAlong(box, view));
    }
  }
  return words;
}

/** Places along the middle of a line of text, three rows deep. */
function placesAlong(line: DOMRect, view: DOMRect): Place[] {
  const y = (line.top + line.height / 2 - view.top) / dotSize;
  const places: Place[] = [];
  for (let left = line.left - view.left; left < line.right - view.left; left += dotSize * 2) {
    for (const row of [-1, 0, 1]) places.push({ x: left / dotSize, y: y + row });
  }
  return places;
}
