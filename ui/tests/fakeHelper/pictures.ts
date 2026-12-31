import { crc32, deflateSync } from "node:zlib";

// Made-up charts, drawn as PNG files.

type Colour = [red: number, green: number, blue: number];

const width = 960;
const height = 540;
const paper: Colour = [250, 250, 252];
const line: Colour = [214, 216, 224];

function chunk(type: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(type), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const sum = Buffer.alloc(4);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, sum]);
}

/** The height of the water at a point across the chart, from 0 to 1. */
function tide(across: number): number {
  return 0.5 + 0.28 * Math.sin(across * 13) + 0.1 * Math.sin(across * 26 + 1);
}

/** A tide chart: water in the colour given, over lines for each hour and height. */
export function drawTideChart(water: Colour): Buffer {
  const rows: Buffer[] = [];
  for (let y = 0; y < height; y++) {
    // Each row starts with the number of its filter, and 0 is none.
    const row = Buffer.alloc(1 + width * 3);
    for (let x = 0; x < width; x++) {
      const isWater = 1 - y / height < tide(x / width);
      const isLine = y % 90 === 0 || x % 80 === 0;
      row.set(isWater ? water : isLine ? line : paper, 1 + x * 3);
    }
    rows.push(row);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  // 8 bits for each of red, green and blue.
  header.set([8, 2], 8);
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([signature, chunk("IHDR", header), chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}
