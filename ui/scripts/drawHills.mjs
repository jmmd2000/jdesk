// Draws src/lib/assets/hills.png, the dithered hills behind empty space. Run it with `pnpm --filter jdesk-ui draw:hills`.
// The picture is used as a mask, so only its transparency matters and its colour comes from the stylesheet.
import { writeFileSync } from "node:fs";
import path from "node:path";
import { crc32, deflateSync } from "node:zlib";

const columns = 1280;
const rows = 132;
/** Each dot is 3 CSS pixels wide, drawn twice as large so it stays sharp on a dense screen. */
const dotSize = 6;
/** How many rows a hill takes to reach its full density. */
const fade = 5;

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
];

const hills = [
  { crest: 54, height: 17, wave: 0.019, shift: 0.6, density: 0.13 },
  { crest: 80, height: 15, wave: 0.013, shift: 2.9, density: 0.17 },
  { crest: 106, height: 11, wave: 0.024, shift: 4.4, density: 0.2 },
];

/** A repeatable value from 0 to 1 for a whole number. */
function scatter(number) {
  const value = Math.sin(number * 127.1 + 311.7) * 43758.5453;
  return value - Math.floor(value);
}

/** Smooth noise along one line, from 0 to 1. */
function noise(position) {
  const whole = Math.floor(position);
  const part = position - whole;
  const eased = part * part * (3 - 2 * part);
  return scatter(whole) * (1 - eased) + scatter(whole + 1) * eased;
}

/** The row where a hill starts in one column. */
function crestRow(hill, hillIndex, column) {
  const swell = 0.6 * Math.sin(column * hill.wave + hill.shift) + 0.4 * Math.sin(column * hill.wave * 2.3 + hill.shift * 1.7);
  const roughness = noise(column * 0.045 + hillIndex * 40) - 0.5;
  return hill.crest + hill.height * (swell + roughness);
}

function hasDot(column, row) {
  let density = 0;
  hills.forEach((hill, hillIndex) => {
    const depth = (row - crestRow(hill, hillIndex, column)) / fade;
    density += Math.min(1, Math.max(0, depth)) * hill.density;
  });
  return density > (thresholds[row % 8][column % 8] + 0.5) / 64;
}

function chunk(type, data) {
  const typeAndData = Buffer.concat([Buffer.from(type), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(typeAndData));
  return Buffer.concat([length, typeAndData, checksum]);
}

/** A PNG with one bit per pixel and two colours: transparent and black. */
function encodePicture(width, height, isFilled) {
  const bytesPerLine = 1 + Math.ceil(width / 8);
  const pixels = Buffer.alloc(bytesPerLine * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (isFilled(x, y)) pixels[y * bytesPerLine + 1 + (x >> 3)] |= 128 >> (x & 7);
    }
  }

  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 1; // bits per pixel
  header[9] = 3; // colours come from the palette

  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const palette = Buffer.alloc(6);
  const transparency = Buffer.from([0, 255]);
  return Buffer.concat([signature, chunk("IHDR", header), chunk("PLTE", palette), chunk("tRNS", transparency), chunk("IDAT", deflateSync(pixels, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}

const dots = Array.from({ length: rows }, (_, row) => Array.from({ length: columns }, (_, column) => hasDot(column, row)));
const picture = encodePicture(columns * dotSize, rows * dotSize, (x, y) => dots[Math.floor(y / dotSize)][Math.floor(x / dotSize)]);
writeFileSync(path.join(import.meta.dirname, "../src/lib/assets/hills.png"), picture);
