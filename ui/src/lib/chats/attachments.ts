import type { Attachment } from "$lib/messages/rows";

const kilobyte = 1024;
const megabyte = 1024 * kilobyte;

/** No file can be larger than an image can be. */
export const sizeLimit = 5 * megabyte;
/** An agent reads the whole of a text file, so a long one would fill the chat. */
export const textLimit = 256 * kilobyte;

const imageStarts: { type: string; matches: (start: string) => boolean }[] = [
  { type: "image/png", matches: start => start.startsWith("\x89PNG\r\n\x1a\n") },
  { type: "image/jpeg", matches: start => start.startsWith("\xff\xd8\xff") },
  { type: "image/gif", matches: start => start.startsWith("GIF87a") || start.startsWith("GIF89a") },
  { type: "image/webp", matches: start => start.startsWith("RIFF") && start.slice(8, 12) === "WEBP" },
];

/** An image of a kind that every agent takes. */
export function isImage({ mime_type }: Attachment): boolean {
  return imageStarts.some(({ type }) => type === mime_type);
}

function isText(bytes: Uint8Array): boolean {
  if (bytes.includes(0)) return false;
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return true;
  } catch {
    return false;
  }
}

/** The kind of a file from its bytes, because a name can be wrong. Null for one that is not an image or text. */
export function readMimeType(bytes: Uint8Array): string | null {
  const start = String.fromCharCode(...bytes.slice(0, 12));
  const image = imageStarts.find(({ matches }) => matches(start));
  if (image) return image.type;
  return isText(bytes) ? "text/plain" : null;
}

export type FileCheck = { mimeType: string; problem: null } | { problem: string };

/** Whether a file can be sent, and as what. `problem` finishes a sentence that starts with the file's name. */
export function checkFile(bytes: Uint8Array): FileCheck {
  if (bytes.length === 0) return { problem: "is empty" };
  if (bytes.length > sizeLimit) return { problem: `is larger than ${formatSize(sizeLimit)}` };
  const mimeType = readMimeType(bytes);
  if (mimeType === null) return { problem: "is not an image or a text file" };
  if (mimeType === "text/plain" && bytes.length > textLimit) return { problem: `is larger than ${formatSize(textLimit)}, the limit for text` };
  return { mimeType, problem: null };
}

export function formatSize(size: number): string {
  if (size < kilobyte) return `${size} B`;
  // Rounding can reach 1024 KB, which is 1 MB.
  if (Math.round(size / kilobyte) < kilobyte) return `${Math.round(size / kilobyte)} KB`;
  return `${Number((size / megabyte).toFixed(1))} MB`;
}
