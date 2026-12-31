import { eachDot, type Shape } from "./messageShapes";
import { clamp, hasDot, mix, scatter, type Colour } from "./picture";
import type { LoadingEffect, Moment, Scene } from "./scene";

const length = 640;
const fallTime = 430;

interface Grain {
  x: number;
  y: number;
  /** From 0 at the foot of the picture to 1 at its head. */
  climb: number;
  delay: number;
  drop: number;
  colour: Colour;
}

const heaps = new WeakMap<Shape[], { hue: Colour; grains: Grain[] }>();

/** The grains that the messages to come are made of. */
function grainsOf({ shapes, picture, colours, hue }: Scene): Grain[] {
  const known = heaps.get(shapes);
  if (known?.hue === hue) return known.grains;
  const grains: Grain[] = [];
  for (const shape of shapes) {
    const density = (shape.isBubble ? 0.5 : 0.62) * (0.4 + 0.6 * clamp((shape.y + 13) / (picture.height * 0.4)));
    eachDot(shape, (across, down) => {
      const x = shape.x + across;
      const y = shape.y + down;
      // The end of a line thins out.
      const end = shape.isBubble ? 1 : Math.min(1, (shape.width - across) / 12);
      if (y < 0 || !hasDot(density * end, x, y)) return;
      const look = scatter(x * 17.1 + y * 7.9);
      const plain = shape.isBubble ? mix(colours.bubble, hue, 0.25) : colours.text;
      grains.push({ x, y, climb: 1 - y / picture.height, delay: scatter(x * 3.7 + y * 91.3), drop: 34 + look * 30, colour: look > 0.84 ? hue : plain });
    });
  }
  heaps.set(shapes, { hue, grains });
  return grains;
}

function fall({ picture }: Scene, grain: Grain, shown: number): void {
  const part = (shown - grain.climb * 900 - grain.delay * 420) / fallTime;
  if (part <= 0) return;
  if (part < 1) {
    picture.put({ x: grain.x, y: grain.y - (1 - part * part) * grain.drop }, grain.colour, 0.35 + 0.65 * part);
    return;
  }
  // A small bump runs along the lines while the wait goes on.
  const bump = Math.max(0, Math.sin(grain.x * 0.09 - shown / 260) - 0.93) * 32;
  picture.put({ x: grain.x, y: grain.y - bump }, grain.colour);
}

function sink({ picture }: Scene, grain: Grain, arrived: number): void {
  const part = clamp((arrived - grain.climb * 170 - grain.delay * 120) / 230);
  if (part < 1) picture.put({ x: grain.x, y: grain.y + part * part * 7 }, grain.colour, 1 - part);
}

/** Grains fall and pile up into the messages to come, the newest first. They sink away as the real ones show. */
export const sandEffect: LoadingEffect = {
  length,
  draw(scene: Scene, { shown, arrived }: Moment) {
    for (const grain of grainsOf(scene)) {
      if (arrived === null) fall(scene, grain, shown);
      else if (shown - arrived > grain.climb * 900 + grain.delay * 420) sink(scene, grain, arrived);
    }
    return { opacity: arrived === null ? 0 : clamp((arrived - 140) / 300) };
  },
};
