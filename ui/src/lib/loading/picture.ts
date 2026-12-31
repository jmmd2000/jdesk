import { thresholds } from "$lib/dither/thresholds";

export type Colour = readonly [number, number, number];

/** The width of a dot, in CSS pixels. */
export const dotSize = 3;

/** A canvas of dots. Every place is counted in dots. */
export class Picture {
  readonly width: number;
  readonly height: number;
  readonly #context: CanvasRenderingContext2D;
  readonly #image: ImageData;

  constructor(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D) {
    this.width = canvas.width;
    this.height = canvas.height;
    this.#context = context;
    this.#image = context.createImageData(this.width, this.height);
  }

  clear(): void {
    this.#image.data.fill(0);
  }

  /** Draws a dot. Where another is already, the one that covers more stays. */
  put(place: { x: number; y: number }, colour: Colour, cover = 1): void {
    const x = Math.round(place.x);
    const y = Math.round(place.y);
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const { data } = this.#image;
    const index = (y * this.width + x) * 4;
    if (cover * 255 <= data[index + 3]) return;
    data[index] = colour[0];
    data[index + 1] = colour[1];
    data[index + 2] = colour[2];
    data[index + 3] = cover * 255;
  }

  show(): void {
    this.#context.putImageData(this.#image, 0, 0);
  }
}

/** Whether a dither of this density, from 0 to 1, has a dot at the place. */
export function hasDot(density: number, x: number, y: number): boolean {
  return density > thresholds[y & 7][x & 7];
}

export function clamp(value: number): number {
  return Math.min(1, Math.max(0, value));
}

export function easeOut(part: number): number {
  return 1 - (1 - clamp(part)) ** 4;
}

export function mix(from: Colour, to: Colour, part: number): Colour {
  return [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part, from[2] + (to[2] - from[2]) * part];
}

/** A value from 0 to 1 that looks random and is the same for the same seed. */
export function scatter(seed: number): number {
  const value = Math.sin(seed * 127.1 + 311.7) * 43758.5453;
  return value - Math.floor(value);
}
