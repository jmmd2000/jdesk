/** An ordered dither: a dot is drawn where the density is above the threshold of its place in this grid. */
const thresholds = [
  [0, 32, 8, 40, 2, 34, 10, 42],
  [48, 16, 56, 24, 50, 18, 58, 26],
  [12, 44, 4, 36, 14, 46, 6, 38],
  [60, 28, 52, 20, 62, 30, 54, 22],
  [3, 35, 11, 43, 1, 33, 9, 41],
  [51, 19, 59, 27, 49, 17, 57, 25],
  [15, 47, 7, 39, 13, 45, 5, 37],
  [63, 31, 55, 23, 61, 29, 53, 21],
].map(row => row.map(value => (value + 0.5) / 64));

const latticeSize = 256;

/** The same clouds every time: repeatable values from 0 to 1. */
const lattice = Float32Array.from({ length: latticeSize * latticeSize }, (_, index) => {
  const value = Math.sin(index * 127.1 + 311.7) * 43758.5453;
  return value - Math.floor(value);
});

function latticeValue(column: number, row: number): number {
  return lattice[(row & (latticeSize - 1)) * latticeSize + (column & (latticeSize - 1))];
}

function ease(part: number): number {
  return part * part * (3 - 2 * part);
}

/** Smooth noise from 0 to 1. */
function noise(x: number, y: number): number {
  const column = Math.floor(x);
  const row = Math.floor(y);
  const across = ease(x - column);
  const top = latticeValue(column, row) * (1 - across) + latticeValue(column + 1, row) * across;
  const bottom = latticeValue(column, row + 1) * (1 - across) + latticeValue(column + 1, row + 1) * across;
  const down = ease(y - row);
  return top * (1 - down) + bottom * down;
}

/** How thick the clouds are at a place, from 0 to 1. Two layers drift at their own speed, so the shapes change as they go. */
function thicknessAt(x: number, y: number, seconds: number): number {
  const large = noise(x / 64 + seconds * 0.05, y / 34);
  const small = noise(x / 26 - seconds * 0.04 + 90, y / 15 + seconds * 0.03);
  return (0.62 * large + 0.38 * small - 0.46) * 1.2;
}

/** The clouds are worked out for squares of this many dots, and smoothed between them. */
const cellSize = 4;
/** How far around the pointer the clouds move, in dots. */
const reach = 24;
/** The furthest that a cloud is pushed, in dots. */
const furthest = 30;
/** The thickest that a cloud gets. At a half, every other dot is drawn. */
const thickest = 0.5;

/** Clouds that drift. The pointer pushes them along and stirs up new ones on its way, and both ease off once it has passed. */
export class Sky {
  readonly #width: number;
  readonly #height: number;
  readonly #columns: number;
  readonly #rows: number;
  /** For each cell, how far its cloud is pushed, how much of it is stirred up, and how thick it is. */
  readonly #across: Float32Array;
  readonly #down: Float32Array;
  readonly #stirred: Float32Array;
  readonly #thickness: Float32Array;

  constructor(width: number, height: number) {
    this.#width = width;
    this.#height = height;
    // One more on each side, so every dot has a cell to its right and one below.
    this.#columns = Math.ceil(width / cellSize) + 1;
    this.#rows = Math.ceil(height / cellSize) + 1;
    const cellCount = this.#columns * this.#rows;
    this.#across = new Float32Array(cellCount);
    this.#down = new Float32Array(cellCount);
    this.#stirred = new Float32Array(cellCount);
    this.#thickness = new Float32Array(cellCount);
  }

  /** Moves the clouds along the way of the pointer, in steps, so a fast one leaves no gaps. */
  stir(from: { x: number; y: number }, to: { x: number; y: number }): void {
    const length = Math.hypot(to.x - from.x, to.y - from.y);
    const steps = Math.ceil(length / (reach / 3));
    for (let step = 1; step <= steps; step++) {
      const part = step / steps;
      this.#stirAround(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part, (to.x - from.x) / steps, (to.y - from.y) / steps);
    }
  }

  #stirAround(x: number, y: number, across: number, down: number): void {
    const lastColumn = Math.min(this.#columns - 1, Math.floor((x + reach) / cellSize));
    const lastRow = Math.min(this.#rows - 1, Math.floor((y + reach) / cellSize));
    for (let row = Math.max(0, Math.ceil((y - reach) / cellSize)); row <= lastRow; row++) {
      for (let column = Math.max(0, Math.ceil((x - reach) / cellSize)); column <= lastColumn; column++) {
        const distance = Math.hypot(column * cellSize - x, row * cellSize - y);
        const strength = ease(Math.max(0, 1 - distance / reach));
        const cell = row * this.#columns + column;
        this.#across[cell] = clamp(this.#across[cell] + across * strength, -furthest, furthest);
        this.#down[cell] = clamp(this.#down[cell] + down * strength, -furthest, furthest);
        this.#stirred[cell] = clamp(this.#stirred[cell] + strength * 0.12, 0, 0.3);
      }
    }
  }

  /** Lets what the pointer did ease off. */
  settle(seconds: number): void {
    const pushLeft = Math.exp(-seconds * 1.1);
    const stirredLeft = Math.exp(-seconds * 0.7);
    for (let cell = 0; cell < this.#across.length; cell++) {
      this.#across[cell] *= pushLeft;
      this.#down[cell] *= pushLeft;
      this.#stirred[cell] *= stirredLeft;
    }
  }

  /** Sets each dot of the picture to seen or unseen. The clouds thin out towards the top. */
  draw(picture: ImageData, seconds: number): void {
    this.#thicken(seconds);
    for (let y = 0; y < this.#height; y++) {
      const rowStart = Math.floor(y / cellSize) * this.#columns;
      const below = (y % cellSize) / cellSize;
      const limits = thresholds[y % 8];
      for (let x = 0; x < this.#width; x++) {
        const cell = rowStart + Math.floor(x / cellSize);
        const right = (x % cellSize) / cellSize;
        const top = this.#thickness[cell] * (1 - right) + this.#thickness[cell + 1] * right;
        const bottom = this.#thickness[cell + this.#columns] * (1 - right) + this.#thickness[cell + this.#columns + 1] * right;
        const isSeen = top * (1 - below) + bottom * below > limits[x % 8];
        picture.data[(y * this.#width + x) * 4 + 3] = isSeen ? 255 : 0;
      }
    }
  }

  #thicken(seconds: number): void {
    for (let row = 0; row < this.#rows; row++) {
      const fade = Math.min(1, (row * cellSize) / (this.#height * 0.5));
      for (let column = 0; column < this.#columns; column++) {
        const cell = row * this.#columns + column;
        const thickness = thicknessAt(column * cellSize - this.#across[cell], row * cellSize - this.#down[cell], seconds);
        this.#thickness[cell] = clamp(thickness + this.#stirred[cell], 0, thickest) * fade;
      }
    }
  }
}

function clamp(value: number, least: number, most: number): number {
  return Math.min(most, Math.max(least, value));
}
