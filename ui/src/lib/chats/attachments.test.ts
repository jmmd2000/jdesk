import { describe, expect, test } from "vitest";
import { checkFile, formatSize, sizeLimit, textLimit } from "./attachments";

function bytes(text: string, length = text.length): Uint8Array {
  const filled = new Uint8Array(length).fill(97);
  filled.set([...text].map(character => character.charCodeAt(0)));
  return filled;
}

const png = "\x89PNG\r\n\x1a\n";

describe("the check of a file", () => {
  test.each([
    ["image/png", png],
    ["image/jpeg", "\xff\xd8\xff\xe0"],
    ["image/gif", "GIF89a"],
    ["image/webp", "RIFF\x01\x02\x03\x04WEBPVP8 "],
    ["text/plain", "RIFF is a word"],
    ["text/plain", "<svg></svg>"],
  ])("finds %s from the bytes", (mimeType, start) => {
    expect(checkFile(bytes(start))).toEqual({ mimeType, problem: null });
  });

  test("refuses what is not an image or text", () => {
    const refused = { problem: "is not an image or a text file" };
    expect(checkFile(bytes("PK\x03\x04\x00\x00"))).toEqual(refused);
    expect(checkFile(bytes("caf\xe9"))).toEqual(refused);
    expect(checkFile(bytes("RIFF\x01\x02\x03\x04WAVE\x00"))).toEqual(refused);
  });

  test("allows text and images up to their own limits", () => {
    expect(checkFile(bytes("", textLimit)).problem).toBeNull();
    expect(checkFile(bytes("", textLimit + 1)).problem).toBe("is larger than 256 KB, the limit for text");
    expect(checkFile(bytes(png, sizeLimit)).problem).toBeNull();
    expect(checkFile(bytes(png, sizeLimit + 1)).problem).toBe("is larger than 5 MB");
    expect(checkFile(bytes("")).problem).toBe("is empty");
  });
});

test.each([
  [1023, "1023 B"],
  [1024, "1 KB"],
  [1024 * 1024 - 1, "1 MB"],
  [2.5 * 1024 * 1024, "2.5 MB"],
])("a size of %d bytes is %s", (size, words) => {
  expect(formatSize(size)).toBe(words);
});
