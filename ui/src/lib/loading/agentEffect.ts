import { clamp, easeOut, hasDot, mix, scatter } from "./picture";
import type { LoadingEffect, Moment, Scene } from "./scene";

const length = 640;
const flightTime = 560;

function ripple(scene: Scene, shown: number): void {
  const { picture, mark } = scene;
  const begin = clamp(shown / 260);
  for (const dot of mark) {
    const wave = Math.sin(Math.hypot(dot.x, dot.y) * 0.34 - shown / 190);
    const isLit = hasDot((0.6 + 0.42 * wave) * begin, dot.x, dot.y);
    const lift = Math.max(0, wave - 0.75) * 4;
    picture.put(markPlace(scene, dot.x, dot.y - lift), dot.colour, isLit ? 1 : 0.2 * begin);
  }
}

function markPlace({ picture }: Scene, x: number, y: number): { x: number; y: number } {
  return { x: picture.width / 2 + x, y: picture.height * 0.46 + y };
}

/** Each dot of the logo flies to a word, on a bent way of its own. */
function fly(scene: Scene, arrived: number): void {
  const { picture, mark, words, colours } = scene;
  const part = arrived / flightTime;
  const cover = 1 - clamp((part - 0.62) / 0.38);
  mark.forEach((dot, index) => {
    const word = words[Math.floor(scatter(index) * words.length)];
    if (!word) return;
    const way = easeOut((part - scatter(index + 9) * 0.22) / 0.72);
    const from = markPlace(scene, dot.x, dot.y);
    const bend = Math.sin(way * Math.PI) * (scatter(index + 3) - 0.5) * 26;
    const place = { x: from.x + (word.x - from.x) * way + bend, y: from.y + (word.y - from.y) * way };
    picture.put(place, mix(dot.colour, colours.words, way * 0.8), cover);
  });
}

/** The agent's logo with a ripple through it. Its dots become the messages. */
export const agentEffect: LoadingEffect = {
  length,
  draw(scene: Scene, { shown, arrived }: Moment) {
    if (arrived === null) {
      ripple(scene, shown);
      return { opacity: 0 };
    }
    fly(scene, arrived);
    return { opacity: clamp((arrived / flightTime - 0.42) / 0.5) };
  },
};
