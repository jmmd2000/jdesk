import { createHash } from "node:crypto";
import type { IncomingMessage, ServerResponse } from "node:http";
import { readMimeType, sizeLimit } from "../../src/lib/chats/attachments.ts";

// Content files by their hash, in memory.

const contents = new Map<string, Buffer>();

export function hasContent(hash: string): boolean {
  return contents.has(hash);
}

export function readBytes(hash: string): Buffer | undefined {
  return contents.get(hash);
}

/** Keeps the bytes and returns their hash. */
export function storeBytes(bytes: Buffer): string {
  const hash = createHash("sha256").update(bytes).digest("hex");
  contents.set(hash, bytes);
  return hash;
}

export async function storeContent(request: IncomingMessage, response: ServerResponse): Promise<void> {
  const chunks: Buffer[] = [];
  for await (const chunk of request) chunks.push(chunk);
  const bytes = Buffer.concat(chunks);
  if (bytes.length > sizeLimit) {
    response.writeHead(413).end();
    return;
  }
  response.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ hash: storeBytes(bytes) }));
}

/** Only an image gets its own type. Anything else could be a page that runs a script. */
export function serveContent(hash: string, response: ServerResponse): void {
  const bytes = contents.get(hash);
  if (!bytes) {
    response.writeHead(404).end();
    return;
  }
  const type = readMimeType(bytes) ?? "";
  const headers = { "content-security-policy": "default-src 'none'; frame-ancestors 'none'", "x-content-type-options": "nosniff" };
  response.writeHead(200, { ...headers, "content-type": type.startsWith("image/") ? type : "application/octet-stream" }).end(bytes);
}
