import { contentReply } from "$lib/messages/replies";
import { readPageSecret } from "./signIn";
import { ConnectionLostError, RequestError } from "./rpcSocket";

/** Where the helper serves a content file. */
export function contentAddress(hash: string): string {
  return `/content/${hash}`;
}

function checkAnswer({ ok, status }: Response): void {
  if (!ok) throw new RequestError(`The helper answered ${status}`, status === 401 ? "not_signed_in" : undefined);
}

/** Gives the helper a file's bytes and returns their hash. It has a route of its own, because a large message would hold up the socket. */
export async function uploadContent(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  let response: Response;
  try {
    response = await fetch("/content", { method: "POST", headers: { "content-type": "application/octet-stream", "x-page-secret": readPageSecret() ?? "" }, body: bytes });
  } catch {
    throw new ConnectionLostError("/content");
  }
  checkAnswer(response);
  return contentReply.parse(await response.json()).hash;
}

export async function readContentText(hash: string): Promise<string> {
  let response: Response;
  try {
    response = await fetch(contentAddress(hash));
  } catch {
    throw new ConnectionLostError("/content");
  }
  checkAnswer(response);
  return response.text();
}
