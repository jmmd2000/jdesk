import { z } from "zod";
import { uncheckedRow } from "./rows";

// The helper's replies to requests. Every read carries the change number of the snapshot it was made from.

export const helloReply = z.object({ version: z.string(), change: z.number().int() });

/** A page of `chat` and `project` rows. `next` is the cursor of the next page, and null on the last one. */
export const chatsListReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  next: z.string().nullable(),
});

/** A page of one chat's rows, with their turns and segments. `before` is the position to ask for next, and null once the first row is in. */
export const chatHistoryReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  before: z.number().int().nullable(),
});

/** `change` is the number the page reaches, and `gone` lists the chats that were deleted or rebuilt on the way. */
export const changesSinceReply = z.object({
  change: z.number().int(),
  rows: z.array(uncheckedRow),
  gone: z.array(z.string()),
  more: z.boolean(),
});
