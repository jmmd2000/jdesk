// A browser is signed in with a cookie, which the page can't read, and a page secret, which it sends itself.

const storageKey = "page_secret";
const fragmentStart = "#page_secret=";
const secretForm = /^[0-9a-f]{64}$/;
/** A helper that hangs counts as one that doesn't answer. */
const checkLimit = 5_000;

/** Moves the secret from the address that `jdesk open` leads to into the browser's storage. It has to run before SvelteKit reads the address. */
export function keepPageSecret(): void {
  if (!location.hash.startsWith(fragmentStart)) return;
  const secret = location.hash.slice(fragmentStart.length);
  if (secretForm.test(secret)) localStorage.setItem(storageKey, secret);
  history.replaceState(history.state, "", location.pathname + location.search);
}

/** Read again for each connection, because another tab can have signed in since. */
export function readPageSecret(): string | null {
  return localStorage.getItem(storageKey);
}

/** Whether the helper is there and doesn't know the browser. A page can't see why its WebSocket was refused, and a plain request can. */
export async function isSignedOut(): Promise<boolean> {
  try {
    const response = await fetch("/api", { signal: AbortSignal.timeout(checkLimit) });
    return response.status === 401;
  } catch {
    return false;
  }
}
