import { z } from "zod";

// The JSON-RPC 2.0 envelope around every message from the helper.

const version = z.literal("2.0");

/** The interface numbers its requests. An answer to a request that couldn't be read has no ID. */
const requestID = z.union([z.number(), z.string()]);

export const result = z.object({ jsonrpc: version, id: requestID, result: z.unknown() });
export const failure = z.object({
  jsonrpc: version,
  id: requestID.nullable(),
  /** `data.code` names the problem, such as `already_answered`. JSON-RPC keeps `code` for a number. */
  error: z.object({ code: z.number().int(), message: z.string(), data: z.object({ code: z.string() }).optional().catch(undefined) }),
});
/** `params` is left out of a message that has none, such as `behind`. */
const notification = z.object({ jsonrpc: version, method: z.string(), params: z.unknown().optional() });

export const envelope = z.union([failure, notification, result]);
