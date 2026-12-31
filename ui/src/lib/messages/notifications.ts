import { z } from "zod";
import { uncheckedRow } from "./rows";

// What the helper sends without being asked.

/** The rows of one write. `change` is the write's number. */
export const changedMessage = z.object({ change: z.number().int(), rows: z.array(uncheckedRow) });

/** New text of a reply that is still being written. `offset` is where it starts, counted as JavaScript counts a string's length. */
export const streamMessage = z.object({ id: z.string(), offset: z.number().int().nonnegative(), text: z.string() });
export type StreamMessage = z.infer<typeof streamMessage>;

/** The chat was rebuilt or deleted. */
export const goneMessage = z.object({ chat_id: z.string() });
