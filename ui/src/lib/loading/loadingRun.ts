import type { LoadingStyle } from "./loadingChoice.svelte";

/** A chat that loads faster shows no loading state. */
export const quietTime = 400;

/** One wait for a chat. */
export interface LoadingRun {
  /** The chat's ID, or that of the session that becomes the chat. */
  id: string;
  /** What the made-up messages are drawn from. */
  seed: string;
  style: LoadingStyle;
  startedAt: number;
}

let current: LoadingRun | null = null;

/** Goes on with the run of this chat if it has one, so that it doesn't start again on the chat's own screen. */
export function startRun(id: string, now: number, nextStyle: () => LoadingStyle): LoadingRun {
  if (current?.id !== id) current = { id, seed: id, style: nextStyle(), startedAt: now };
  return current;
}

/** Gives the run of a session to the chat that it became. */
export function passRun(sessionID: string, chatID: string): void {
  if (current?.id === sessionID) current = { ...current, id: chatID };
}

export function hasRun(id: string): boolean {
  return current?.id === id;
}

export function endRun(id: string): void {
  if (current?.id === id) current = null;
}
