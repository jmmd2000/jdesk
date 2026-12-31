import { z } from "zod";

// The JSON-RPC 2.0 envelope around every message from the helper.

const version = z.literal("2.0");

const result = z.object({ jsonrpc: version, id: z.number().int(), result: z.unknown() });
const failure = z.object({
  jsonrpc: version,
  id: z.number().int(),
  /** `data.code` names the problem, such as `already_answered`. JSON-RPC keeps `code` for a number. */
  error: z.object({ code: z.number().int(), message: z.string(), data: z.object({ code: z.string() }).optional().catch(undefined) }),
});
/** `params` is left out of a message that has none, such as `behind`. */
const notification = z.object({ jsonrpc: version, method: z.string(), params: z.unknown().optional() });

export const envelope = z.union([failure, notification, result]);
