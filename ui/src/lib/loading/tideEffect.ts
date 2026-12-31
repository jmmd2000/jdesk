import { eachDot, type Shape } from "./messageShapes";
import { clamp, hasDot, mix } from "./picture";
import type { LoadingEffect, Moment, Scene } from "./scene";

const length = 640;
/** From one wave to the next. */
const waveTime = 2_100;
const nothing = 0;
const line = 1;
const bubble = 2;

const maps = new WeakMap<Shape[], Uint8Array>();

/** What is at each place: a line, a bubble or nothing. */
function mapOf({ shapes, picture }: Scene): Uint8Array {
  const known = maps.get(shapes);
  if (known) return known;
  const map = new Uint8Array(picture.width * picture.height);
  for (const shape of shapes) {
    eachDot(shape, (x, y) => {
      const row = shape.y + y;
      if (row >= 0 && row < picture.height) map[row * picture.width + shape.x + x] = shape.isBubble ? bubble : line;
    });
  }
  maps.set(shapes, map);
  return map;
}

/** How bright the wave is at a distance under its crest. In front of the crest it ends at once, and behind it fades. */
function glowAt(distance: number, tail: number): number {
  return distance < 0 ? Math.exp(-((distance / 5) ** 2)) : Math.exp(-distance / tail);
}

/** Waves in the agent's colour roll up over the messages to come. The last one leaves the real ones behind it. */
export const tideEffect: LoadingEffect = {
  length,
  draw(scene: Scene, { shown, arrived }: Moment) {
    const { picture, colours, hue } = scene;
    const { width, height } = picture;
    const map = mapOf(scene);
    const begin = clamp(shown / 260);
    const isLast = arrived !== null;
    const crest = isLast ? height + 10 - (arrived / length) * (height + 40) : height + 14 - ((shown % waveTime) / waveTime) * (height + 70);
    const tail = isLast ? 7 : 20;

    for (let x = 0; x < width; x++) {
      const edge = crest + 3.2 * Math.sin(x * 0.07 + shown / 420) + 2.2 * Math.sin(x * 0.17 - shown / 310);
      for (let y = 0; y < height; y++) {
        const kind = map[y * width + x];
        const distance = y - edge;
        const isPassed = isLast && distance > 0;
        const glow = glowAt(distance, tail);
        const still = kind === nothing || isPassed ? 0 : (kind === bubble ? 0.34 : 0.42) * (0.35 + (0.65 * y) / height);
        const density = (still + glow * (kind === nothing ? 0.3 : 0.62)) * begin;
        if (hasDot(density, x, y)) picture.put({ x, y }, mix(kind === bubble ? colours.bubble : colours.text, hue, clamp(glow * 1.25)));
      }
    }
    return isLast ? { opacity: 1, top: crest + 4 } : { opacity: 0 };
  },
};
