import type { ErrorCode } from "$lib/generated/api";
import { ConnectionLostError, RequestError } from "./rpcSocket";

const problems: Partial<Record<ErrorCode, string>> = {
  already_answered: "Already answered",
  agent_unavailable: "The agent isn't installed",
  content_missing: "An attachment is gone. Add it again",
  folder_changed: "The folder changed. Check the list again",
  folder_missing: "Folder not found",
  live_limit: "Too many chats are awake",
  low_memory: "Too little memory is free. Close something first",
  nothing_said: "Nothing was said in it yet",
  not_closed: "The other program didn't close",
  not_queued: "The message was sent already",
  not_signed_in: "Not signed in. Run jdesk open",
  not_running: "The turn has ended",
  open_elsewhere: "Open in another program",
  option_refused: "The agent didn't take it",
  preview_changed: "The chat changed. Read the new text",
  session_gone: "The agent no longer has this chat",
  summaries_off: "Summaries are off in the settings",
  turn_running: "A turn is still running",
  unknown_artefact: "The artefact is gone",
  unknown_method: "Not available yet",
};

/** Whether the helper gave this name to the problem. */
export function hasCode(error: unknown, code: ErrorCode): boolean {
  return error instanceof RequestError && error.code === code;
}

/** A failed request in words. The helper's own message stands in for a problem with no words here. */
export function describeProblem(error: unknown): string {
  if (error instanceof ConnectionLostError) return "Can't reach the helper";
  if (error instanceof RequestError) {
    const words: Partial<Record<string, string>> = problems;
    return words[error.code ?? ""] ?? error.message;
  }
  return "The helper's answer could not be read";
}

/** What went wrong with sending a message. Only an answer with an error, or no connection to begin with, is certain to mean that it was not sent. */
export function describeSendProblem(error: unknown): string {
  const isUnsent = error instanceof RequestError || (error instanceof ConnectionLostError && !error.wasSent);
  return `${isUnsent ? "Not sent" : "May not have been sent"}. ${describeProblem(error)}.`;
}
